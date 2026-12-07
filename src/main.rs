use bdf2::Font;
use chrono::Local;
use smithay_client_toolkit::{
    compositor::{CompositorHandler, CompositorState, FrameCallbackData},
    delegate_registry,
    dispatch2::Dispatch2,
    output::{OutputHandler, OutputState},
    registry::{ProvidesRegistryState, RegistryState},
    registry_handlers,
    seat::{Capability, SeatHandler, SeatState},
    shell::{
        WaylandSurface,
        wlr_layer::{
            Anchor, KeyboardInteractivity, Layer, LayerShell, LayerShellHandler, LayerSurface,
            LayerSurfaceConfigure,
        },
    },
    shm::{Shm, ShmHandler, slot::SlotPool},
};
use std::collections::HashMap;
use wayland_client::{
    Connection, QueueHandle,
    globals::registry_queue_init,
    protocol::{
        wl_output::{Transform, WlOutput},
        wl_region::WlRegion,
        wl_seat::WlSeat,
        wl_shm::Format,
        wl_surface::WlSurface,
    },
};
const FONT_WIDTH: u32 = 6;
const FONT_HEIGHT: u32 = 12;
const WIDTH: u32 = FONT_WIDTH * 8;
const HEIGHT: u32 = FONT_HEIGHT;
fn main() {
    let conn = Connection::connect_to_env().unwrap();
    let (globals, mut event_queue) = registry_queue_init(&conn).unwrap();
    let qh = event_queue.handle();
    let compositor = CompositorState::bind(&globals, &qh).expect("wl_compositor is not available");
    let layer_shell = LayerShell::bind(&globals, &qh).expect("layer shell is not available");
    let shm = Shm::bind(&globals, &qh).expect("wl_shm is not available");
    let pool = SlotPool::new((WIDTH * HEIGHT * 4) as usize, &shm).expect("Failed to create pool");
    let mut simple_layer = SimpleLayer {
        font: bdf2::read(&include_bytes!("../ter-u12n.bdf")[..]).unwrap(),
        registry_state: RegistryState::new(&globals),
        seat_state: SeatState::new(&globals, &qh),
        output_state: OutputState::new(&globals, &qh),
        compositor,
        layer_shell,
        shm,
        exit: false,
        pool,
        layers: HashMap::new(),
        time: 0,
    };
    loop {
        event_queue.blocking_dispatch(&mut simple_layer).unwrap();
        if simple_layer.exit {
            println!("exiting example");
            break;
        }
    }
}
struct SimpleLayer {
    font: Font,
    registry_state: RegistryState,
    seat_state: SeatState,
    output_state: OutputState,
    compositor: CompositorState,
    layer_shell: LayerShell,
    shm: Shm,
    exit: bool,
    pool: SlotPool,
    layers: HashMap<WlOutput, LayerSurface>,
    time: u32,
}
impl Dispatch2<WlRegion, SimpleLayer> for () {
    fn event(
        &self,
        _: &mut SimpleLayer,
        _: &WlRegion,
        _: <WlRegion as wayland_client::Proxy>::Event,
        _: &Connection,
        _: &QueueHandle<SimpleLayer>,
    ) {
    }
}
impl CompositorHandler for SimpleLayer {
    fn scale_factor_changed(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _surface: &WlSurface,
        _new_factor: i32,
    ) {
    }
    fn transform_changed(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _surface: &WlSurface,
        _new_transform: Transform,
    ) {
    }
    fn frame(
        &mut self,
        _conn: &Connection,
        qh: &QueueHandle<Self>,
        surface: &WlSurface,
        time: u32,
    ) {
        if self.time != time / 100 {
            self.time = time / 100;
            self.draw_surface(qh, surface);
        } else {
            surface.frame(qh, FrameCallbackData(surface.clone()));
            surface.commit();
        }
    }
    fn surface_enter(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _surface: &WlSurface,
        _output: &WlOutput,
    ) {
    }
    fn surface_leave(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _surface: &WlSurface,
        _output: &WlOutput,
    ) {
    }
}
impl OutputHandler for SimpleLayer {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.output_state
    }
    fn new_output(&mut self, _conn: &Connection, qh: &QueueHandle<Self>, output: WlOutput) {
        let surface = self.compositor.create_surface(qh);
        let region = self.compositor.wl_compositor().create_region(qh, ());
        surface.set_input_region(Some(&region));
        region.destroy();
        let layer = self.layer_shell.create_layer_surface(
            qh,
            surface,
            Layer::Overlay,
            Some(format!("wlclock {}", self.layers.len())),
            Some(&output),
        );
        layer.set_anchor(Anchor::BOTTOM | Anchor::RIGHT);
        layer.set_keyboard_interactivity(KeyboardInteractivity::None);
        layer.set_size(WIDTH, HEIGHT);
        layer.set_exclusive_zone(-1);
        layer.commit();
        self.layers.insert(output.clone(), layer);
    }
    fn update_output(&mut self, _conn: &Connection, _qh: &QueueHandle<Self>, _output: WlOutput) {}
    fn output_destroyed(&mut self, _conn: &Connection, _qh: &QueueHandle<Self>, output: WlOutput) {
        self.layers.remove(&output);
    }
}
impl LayerShellHandler for SimpleLayer {
    fn closed(&mut self, _conn: &Connection, _qh: &QueueHandle<Self>, _layer: &LayerSurface) {
        self.exit = true;
    }
    fn configure(
        &mut self,
        _conn: &Connection,
        qh: &QueueHandle<Self>,
        layer: &LayerSurface,
        configure: LayerSurfaceConfigure,
        _serial: u32,
    ) {
        if configure.new_size.0 != WIDTH || configure.new_size.1 != HEIGHT {
            panic!()
        }
        self.draw_surface(qh, layer.wl_surface());
    }
}
impl SeatHandler for SimpleLayer {
    fn seat_state(&mut self) -> &mut SeatState {
        &mut self.seat_state
    }
    fn new_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlSeat) {}
    fn new_capability(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _seat: WlSeat,
        _capability: Capability,
    ) {
    }
    fn remove_capability(
        &mut self,
        _conn: &Connection,
        _: &QueueHandle<Self>,
        _: WlSeat,
        _capability: Capability,
    ) {
    }
    fn remove_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlSeat) {}
}
impl ShmHandler for SimpleLayer {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm
    }
}
impl SimpleLayer {
    pub fn draw_surface(&mut self, qh: &QueueHandle<Self>, surface: &WlSurface) {
        let time = Local::now()
            .format("%H:%M:%S")
            .to_string()
            .chars()
            .collect::<Vec<char>>();
        let (buffer, canvas) = self
            .pool
            .create_buffer(
                WIDTH as i32,
                HEIGHT as i32,
                WIDTH as i32 * 4,
                Format::Argb8888,
            )
            .expect("create buffer");
        for (i, [b, g, r, a]) in canvas.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let x = i % WIDTH as usize;
            let y = i / WIDTH as usize;
            let inner_x = x % FONT_WIDTH as usize;
            let inner_y = y % FONT_HEIGHT as usize;
            let char_x = x / FONT_WIDTH as usize;
            let char = time[char_x];
            if self
                .font
                .glyphs()
                .get(&char)
                .unwrap()
                .get(inner_x as u32, inner_y as u32)
            {
                *a = 0xff;
                *r = 0xff;
                *g = 0xff;
                *b = 0xff;
            } else {
                *a = 0x66;
                *r = 0x00;
                *g = 0x00;
                *b = 0x00;
            }
        }
        surface.damage_buffer(0, 0, WIDTH as i32, HEIGHT as i32);
        surface.frame(qh, FrameCallbackData(surface.clone()));
        buffer.attach_to(surface).expect("buffer attach");
        surface.commit();
    }
}
delegate_registry!(SimpleLayer);
impl ProvidesRegistryState for SimpleLayer {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry_state
    }
    registry_handlers![OutputState, SeatState];
}
smithay_client_toolkit::delegate_dispatch2!(SimpleLayer);
