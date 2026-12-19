use egui::epaint::{ImageDelta, Primitive, Vertex};
use egui::{ClippedPrimitive, ImageData, TextureId, TexturesDelta};
use std::collections::HashMap;
use std::ffi::c_void;
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Direct3D::Fxc::D3DCompile;
use windows::Win32::Graphics::Direct3D::{D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST, ID3DBlob};
use windows::Win32::Graphics::Direct3D11::{
    D3D11_BIND_CONSTANT_BUFFER, D3D11_BIND_INDEX_BUFFER, D3D11_BIND_SHADER_RESOURCE,
    D3D11_BIND_VERTEX_BUFFER, D3D11_BLEND_DESC, D3D11_BLEND_INV_SRC_ALPHA, D3D11_BLEND_ONE,
    D3D11_BLEND_OP_ADD, D3D11_BUFFER_DESC, D3D11_COLOR_WRITE_ENABLE_ALL, D3D11_COMPARISON_ALWAYS,
    D3D11_CPU_ACCESS_WRITE, D3D11_CULL_NONE, D3D11_DEPTH_STENCIL_DESC, D3D11_DEPTH_WRITE_MASK_ZERO,
    D3D11_FILL_SOLID, D3D11_FILTER_MIN_MAG_MIP_LINEAR, D3D11_INPUT_ELEMENT_DESC,
    D3D11_INPUT_PER_VERTEX_DATA, D3D11_MAP_WRITE_DISCARD, D3D11_MAPPED_SUBRESOURCE,
    D3D11_RASTERIZER_DESC, D3D11_RENDER_TARGET_BLEND_DESC, D3D11_SAMPLER_DESC,
    D3D11_SUBRESOURCE_DATA, D3D11_TEXTURE_ADDRESS_CLAMP, D3D11_TEXTURE2D_DESC, D3D11_USAGE_DEFAULT,
    D3D11_USAGE_DYNAMIC, D3D11_VIEWPORT, ID3D11BlendState, ID3D11Buffer, ID3D11DepthStencilState,
    ID3D11Device, ID3D11DeviceContext, ID3D11InputLayout, ID3D11PixelShader, ID3D11RasterizerState,
    ID3D11RenderTargetView, ID3D11SamplerState, ID3D11ShaderResourceView, ID3D11Texture2D,
    ID3D11VertexShader,
};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_FORMAT_R8G8B8A8_UNORM, DXGI_FORMAT_R32_UINT, DXGI_FORMAT_R32G32_FLOAT, DXGI_SAMPLE_DESC,
};
use windows::core::PCSTR;

const SHADER_HLSL: &[u8] = b"
cbuffer ScreenBuffer : register(b0) {
    float2 screen_size;
    float2 _pad;
};

struct VSInput {
    float2 pos : POSITION;
    float2 uv  : TEXCOORD0;
    float4 col : COLOR0;
};

struct PSInput {
    float4 pos : SV_POSITION;
    float2 uv  : TEXCOORD0;
    float4 col : COLOR0;
};

Texture2D font_tex : register(t0);
SamplerState font_sampler : register(s0);

PSInput vs_main(VSInput input) {
    PSInput output;
    output.pos = float4(
        2.0 * input.pos.x / screen_size.x - 1.0,
        1.0 - 2.0 * input.pos.y / screen_size.y,
        0.0,
        1.0
    );
    output.uv = input.uv;
    output.col = input.col;
    return output;
}

float4 ps_main(PSInput input) : SV_TARGET {
    return input.col * font_tex.Sample(font_sampler, input.uv);
}
";

#[repr(C)]
struct ScreenConstants {
    screen_size: [f32; 2],
    _pad: [f32; 2],
}

struct ManagedTexture {
    tex: ID3D11Texture2D,
    srv: ID3D11ShaderResourceView,
    width: usize,
    height: usize,
    rgba: Vec<u8>,
}

/// Pure-Rust D3D11 immediate-mode renderer for `egui 0.31` (`dank-ui`).
pub struct EguiDx11Renderer {
    vs: ID3D11VertexShader,
    ps: ID3D11PixelShader,
    input_layout: ID3D11InputLayout,
    constant_buffer: ID3D11Buffer,
    blend_state: ID3D11BlendState,
    rasterizer_state: ID3D11RasterizerState,
    depth_stencil_state: ID3D11DepthStencilState,
    sampler_state: ID3D11SamplerState,
    vertex_buffer: Option<ID3D11Buffer>,
    vertex_capacity: usize,
    index_buffer: Option<ID3D11Buffer>,
    index_capacity: usize,
    textures: HashMap<TextureId, ManagedTexture>,
}

unsafe fn compile_shader(entry: &[u8], target: &[u8]) -> Option<ID3DBlob> {
    let mut blob: Option<ID3DBlob> = None;
    let mut err: Option<ID3DBlob> = None;
    let hr = unsafe {
        D3DCompile(
            SHADER_HLSL.as_ptr() as *const c_void,
            SHADER_HLSL.len(),
            None,
            None,
            None,
            PCSTR(entry.as_ptr()),
            PCSTR(target.as_ptr()),
            0,
            0,
            &mut blob,
            Some(&mut err),
        )
    };
    if hr.is_err() {
        return None;
    }
    blob
}

impl EguiDx11Renderer {
    pub unsafe fn new(device: &ID3D11Device) -> Option<Self> {
        let vs_blob = unsafe { compile_shader(b"vs_main\0", b"vs_4_0\0") }?;
        let ps_blob = unsafe { compile_shader(b"ps_main\0", b"ps_4_0\0") }?;

        let vs_bytes = unsafe {
            std::slice::from_raw_parts(
                vs_blob.GetBufferPointer() as *const u8,
                vs_blob.GetBufferSize(),
            )
        };
        let ps_bytes = unsafe {
            std::slice::from_raw_parts(
                ps_blob.GetBufferPointer() as *const u8,
                ps_blob.GetBufferSize(),
            )
        };

        let mut vs: Option<ID3D11VertexShader> = None;
        unsafe { device.CreateVertexShader(vs_bytes, None, Some(&mut vs)) }.ok()?;
        let mut ps: Option<ID3D11PixelShader> = None;
        unsafe { device.CreatePixelShader(ps_bytes, None, Some(&mut ps)) }.ok()?;

        let elements = [
            D3D11_INPUT_ELEMENT_DESC {
                SemanticName: PCSTR(b"POSITION\0".as_ptr()),
                SemanticIndex: 0,
                Format: DXGI_FORMAT_R32G32_FLOAT,
                InputSlot: 0,
                AlignedByteOffset: 0,
                InputSlotClass: D3D11_INPUT_PER_VERTEX_DATA,
                InstanceDataStepRate: 0,
            },
            D3D11_INPUT_ELEMENT_DESC {
                SemanticName: PCSTR(b"TEXCOORD\0".as_ptr()),
                SemanticIndex: 0,
                Format: DXGI_FORMAT_R32G32_FLOAT,
                InputSlot: 0,
                AlignedByteOffset: 8,
                InputSlotClass: D3D11_INPUT_PER_VERTEX_DATA,
                InstanceDataStepRate: 0,
            },
            D3D11_INPUT_ELEMENT_DESC {
                SemanticName: PCSTR(b"COLOR\0".as_ptr()),
                SemanticIndex: 0,
                Format: DXGI_FORMAT_R8G8B8A8_UNORM,
                InputSlot: 0,
                AlignedByteOffset: 16,
                InputSlotClass: D3D11_INPUT_PER_VERTEX_DATA,
                InstanceDataStepRate: 0,
            },
        ];

        let mut input_layout: Option<ID3D11InputLayout> = None;
        unsafe { device.CreateInputLayout(&elements, vs_bytes, Some(&mut input_layout)) }.ok()?;

        let cb_desc = D3D11_BUFFER_DESC {
            ByteWidth: std::mem::size_of::<ScreenConstants>() as u32,
            Usage: D3D11_USAGE_DYNAMIC,
            BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32,
            CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0 as u32,
            ..Default::default()
        };
        let mut constant_buffer: Option<ID3D11Buffer> = None;
        unsafe { device.CreateBuffer(&cb_desc, None, Some(&mut constant_buffer)) }.ok()?;

        let mut blend_desc = D3D11_BLEND_DESC::default();
        blend_desc.RenderTarget[0] = D3D11_RENDER_TARGET_BLEND_DESC {
            BlendEnable: true.into(),
            SrcBlend: D3D11_BLEND_ONE,
            DestBlend: D3D11_BLEND_INV_SRC_ALPHA,
            BlendOp: D3D11_BLEND_OP_ADD,
            SrcBlendAlpha: D3D11_BLEND_ONE,
            DestBlendAlpha: D3D11_BLEND_INV_SRC_ALPHA,
            BlendOpAlpha: D3D11_BLEND_OP_ADD,
            RenderTargetWriteMask: D3D11_COLOR_WRITE_ENABLE_ALL.0 as u8,
        };
        let mut blend_state: Option<ID3D11BlendState> = None;
        unsafe { device.CreateBlendState(&blend_desc, Some(&mut blend_state)) }.ok()?;

        let rast_desc = D3D11_RASTERIZER_DESC {
            FillMode: D3D11_FILL_SOLID,
            CullMode: D3D11_CULL_NONE,
            ScissorEnable: true.into(),
            DepthClipEnable: true.into(),
            ..Default::default()
        };
        let mut rasterizer_state: Option<ID3D11RasterizerState> = None;
        unsafe { device.CreateRasterizerState(&rast_desc, Some(&mut rasterizer_state)) }.ok()?;

        let ds_desc = D3D11_DEPTH_STENCIL_DESC {
            DepthEnable: false.into(),
            DepthWriteMask: D3D11_DEPTH_WRITE_MASK_ZERO,
            DepthFunc: D3D11_COMPARISON_ALWAYS,
            StencilEnable: false.into(),
            ..Default::default()
        };
        let mut depth_stencil_state: Option<ID3D11DepthStencilState> = None;
        unsafe { device.CreateDepthStencilState(&ds_desc, Some(&mut depth_stencil_state)) }.ok()?;

        let samp_desc = D3D11_SAMPLER_DESC {
            Filter: D3D11_FILTER_MIN_MAG_MIP_LINEAR,
            AddressU: D3D11_TEXTURE_ADDRESS_CLAMP,
            AddressV: D3D11_TEXTURE_ADDRESS_CLAMP,
            AddressW: D3D11_TEXTURE_ADDRESS_CLAMP,
            ComparisonFunc: D3D11_COMPARISON_ALWAYS,
            ..Default::default()
        };
        let mut sampler_state: Option<ID3D11SamplerState> = None;
        unsafe { device.CreateSamplerState(&samp_desc, Some(&mut sampler_state)) }.ok()?;

        Some(Self {
            vs: vs?,
            ps: ps?,
            input_layout: input_layout?,
            constant_buffer: constant_buffer?,
            blend_state: blend_state?,
            rasterizer_state: rasterizer_state?,
            depth_stencil_state: depth_stencil_state?,
            sampler_state: sampler_state?,
            vertex_buffer: None,
            vertex_capacity: 0,
            index_buffer: None,
            index_capacity: 0,
            textures: HashMap::new(),
        })
    }

    unsafe fn update_texture(
        &mut self,
        device: &ID3D11Device,
        ctx: &ID3D11DeviceContext,
        id: TextureId,
        delta: &ImageDelta,
    ) {
        let (w, h, pixels): (usize, usize, Vec<u8>) = match &delta.image {
            ImageData::Color(color) => {
                let mut bytes = Vec::with_capacity(color.pixels.len() * 4);
                for c in &color.pixels {
                    bytes.extend_from_slice(&c.to_array());
                }
                (color.width(), color.height(), bytes)
            }
            ImageData::Font(font) => {
                let mut bytes = Vec::with_capacity(font.pixels.len() * 4);
                for c in font.srgba_pixels(None) {
                    bytes.extend_from_slice(&c.to_array());
                }
                (font.width(), font.height(), bytes)
            }
        };

        if let Some([ox, oy]) = delta.pos {
            if let Some(existing) = self.textures.get_mut(&id) {
                for row in 0..h {
                    let dst_y = oy + row;
                    if dst_y >= existing.height {
                        break;
                    }
                    for col in 0..w {
                        let dst_x = ox + col;
                        if dst_x >= existing.width {
                            break;
                        }
                        let src_idx = (row * w + col) * 4;
                        let dst_idx = (dst_y * existing.width + dst_x) * 4;
                        existing.rgba[dst_idx..dst_idx + 4]
                            .copy_from_slice(&pixels[src_idx..src_idx + 4]);
                    }
                }
                unsafe {
                    ctx.UpdateSubresource(
                        &existing.tex,
                        0,
                        None,
                        existing.rgba.as_ptr() as *const c_void,
                        (existing.width * 4) as u32,
                        0,
                    );
                }
                return;
            }
        }

        let desc = D3D11_TEXTURE2D_DESC {
            Width: w as u32,
            Height: h as u32,
            MipLevels: 1,
            ArraySize: 1,
            Format: DXGI_FORMAT_R8G8B8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
            ..Default::default()
        };

        let init_data = D3D11_SUBRESOURCE_DATA {
            pSysMem: pixels.as_ptr() as *const c_void,
            SysMemPitch: (w * 4) as u32,
            SysMemSlicePitch: 0,
        };

        let mut tex: Option<ID3D11Texture2D> = None;
        if unsafe { device.CreateTexture2D(&desc, Some(&init_data), Some(&mut tex)) }.is_ok() {
            if let Some(tex) = tex {
                let mut srv: Option<ID3D11ShaderResourceView> = None;
                if unsafe { device.CreateShaderResourceView(&tex, None, Some(&mut srv)) }.is_ok() {
                    if let Some(srv) = srv {
                        self.textures.insert(
                            id,
                            ManagedTexture {
                                tex,
                                srv,
                                width: w,
                                height: h,
                                rgba: pixels,
                            },
                        );
                    }
                }
            }
        }
    }

    unsafe fn ensure_buffers(
        &mut self,
        device: &ID3D11Device,
        vtx_count: usize,
        idx_count: usize,
    ) -> bool {
        if self.vertex_buffer.is_none() || vtx_count > self.vertex_capacity {
            let cap = (vtx_count.max(4096)).next_power_of_two();
            let desc = D3D11_BUFFER_DESC {
                ByteWidth: (cap * std::mem::size_of::<Vertex>()) as u32,
                Usage: D3D11_USAGE_DYNAMIC,
                BindFlags: D3D11_BIND_VERTEX_BUFFER.0 as u32,
                CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0 as u32,
                ..Default::default()
            };
            let mut vb: Option<ID3D11Buffer> = None;
            if unsafe { device.CreateBuffer(&desc, None, Some(&mut vb)) }.is_err() {
                return false;
            }
            self.vertex_buffer = vb;
            self.vertex_capacity = cap;
        }

        if self.index_buffer.is_none() || idx_count > self.index_capacity {
            let cap = (idx_count.max(8192)).next_power_of_two();
            let desc = D3D11_BUFFER_DESC {
                ByteWidth: (cap * std::mem::size_of::<u32>()) as u32,
                Usage: D3D11_USAGE_DYNAMIC,
                BindFlags: D3D11_BIND_INDEX_BUFFER.0 as u32,
                CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0 as u32,
                ..Default::default()
            };
            let mut ib: Option<ID3D11Buffer> = None;
            if unsafe { device.CreateBuffer(&desc, None, Some(&mut ib)) }.is_err() {
                return false;
            }
            self.index_buffer = ib;
            self.index_capacity = cap;
        }

        true
    }

    pub unsafe fn render(
        &mut self,
        device: &ID3D11Device,
        ctx: &ID3D11DeviceContext,
        rtv: &ID3D11RenderTargetView,
        screen_size: [f32; 2],
        textures_delta: &TexturesDelta,
        primitives: &[ClippedPrimitive],
    ) {
        for (id, delta) in &textures_delta.set {
            unsafe { self.update_texture(device, ctx, *id, delta) };
        }

        if !primitives.is_empty() {
            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            if unsafe {
                ctx.Map(
                    &self.constant_buffer,
                    0,
                    D3D11_MAP_WRITE_DISCARD,
                    0,
                    Some(&mut mapped),
                )
            }
            .is_ok()
            {
                unsafe {
                    let cb = mapped.pData as *mut ScreenConstants;
                    *cb = ScreenConstants {
                        screen_size,
                        _pad: [0.0, 0.0],
                    };
                    ctx.Unmap(&self.constant_buffer, 0);
                }
            }

            let vp = [D3D11_VIEWPORT {
                TopLeftX: 0.0,
                TopLeftY: 0.0,
                Width: screen_size[0],
                Height: screen_size[1],
                MinDepth: 0.0,
                MaxDepth: 1.0,
            }];

            unsafe {
                ctx.OMSetRenderTargets(Some(&[Some(rtv.clone())]), None);
                ctx.RSSetViewports(Some(&vp));
                ctx.RSSetState(&self.rasterizer_state);
                ctx.OMSetBlendState(&self.blend_state, Some(&[0.0, 0.0, 0.0, 0.0]), 0xFFFFFFFF);
                ctx.OMSetDepthStencilState(&self.depth_stencil_state, 0);

                ctx.IASetInputLayout(&self.input_layout);
                ctx.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
                ctx.VSSetShader(&self.vs, None);
                ctx.VSSetConstantBuffers(0, Some(&[Some(self.constant_buffer.clone())]));
                ctx.PSSetShader(&self.ps, None);
                ctx.PSSetSamplers(0, Some(&[Some(self.sampler_state.clone())]));
            }

            for prim in primitives {
                let Primitive::Mesh(mesh) = &prim.primitive else {
                    continue;
                };
                if mesh.vertices.is_empty() || mesh.indices.is_empty() {
                    continue;
                }
                let Some(tex_entry) = self.textures.get(&mesh.texture_id) else {
                    continue;
                };
                let srv = tex_entry.srv.clone();

                if !unsafe { self.ensure_buffers(device, mesh.vertices.len(), mesh.indices.len()) } {
                    continue;
                }

                let vb = self.vertex_buffer.as_ref().unwrap().clone();
                let ib = self.index_buffer.as_ref().unwrap().clone();

                let mut v_map = D3D11_MAPPED_SUBRESOURCE::default();
                if unsafe { ctx.Map(&vb, 0, D3D11_MAP_WRITE_DISCARD, 0, Some(&mut v_map)) }.is_ok()
                {
                    unsafe {
                        std::ptr::copy_nonoverlapping(
                            mesh.vertices.as_ptr(),
                            v_map.pData as *mut Vertex,
                            mesh.vertices.len(),
                        );
                        ctx.Unmap(&vb, 0);
                    }
                } else {
                    continue;
                }

                let mut i_map = D3D11_MAPPED_SUBRESOURCE::default();
                if unsafe { ctx.Map(&ib, 0, D3D11_MAP_WRITE_DISCARD, 0, Some(&mut i_map)) }.is_ok()
                {
                    unsafe {
                        std::ptr::copy_nonoverlapping(
                            mesh.indices.as_ptr(),
                            i_map.pData as *mut u32,
                            mesh.indices.len(),
                        );
                        ctx.Unmap(&ib, 0);
                    }
                } else {
                    continue;
                }

                let scissor = RECT {
                    left: (prim.clip_rect.min.x.max(0.0)) as i32,
                    top: (prim.clip_rect.min.y.max(0.0)) as i32,
                    right: (prim.clip_rect.max.x.min(screen_size[0])) as i32,
                    bottom: (prim.clip_rect.max.y.min(screen_size[1])) as i32,
                };
                if scissor.right <= scissor.left || scissor.bottom <= scissor.top {
                    continue;
                }

                let stride = std::mem::size_of::<Vertex>() as u32;
                let offset = 0u32;
                unsafe {
                    ctx.RSSetScissorRects(Some(&[scissor]));
                    ctx.IASetVertexBuffers(0, 1, Some(&Some(vb)), Some(&stride), Some(&offset));
                    ctx.IASetIndexBuffer(&ib, DXGI_FORMAT_R32_UINT, 0);
                    ctx.PSSetShaderResources(0, Some(&[Some(srv)]));
                    ctx.DrawIndexed(mesh.indices.len() as u32, 0, 0);
                }
            }
        }

        for id in &textures_delta.free {
            self.textures.remove(id);
        }
    }
}
