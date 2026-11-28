use std::sync::LazyLock;

use ksni::blocking::TrayMethods;

pub enum TrayMsg {
    Toggle,
    Show,
    Quit,
}

pub struct EarsTray {
    pub recording: bool,
    tx: async_channel::Sender<TrayMsg>,
}

pub fn spawn(
    tx: async_channel::Sender<TrayMsg>,
) -> Result<ksni::blocking::Handle<EarsTray>, ksni::Error> {
    // Don't fail if the panel's watcher isn't up yet (or, headless, at all).
    EarsTray {
        recording: false,
        tx,
    }
    .assume_sni_available(true)
    .spawn()
}

fn icon(bytes: &[u8]) -> ksni::Icon {
    let mut reader = png::Decoder::new(bytes).read_info().expect("png");
    let mut buf = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).expect("png frame");
    assert_eq!(info.color_type, png::ColorType::Rgba);
    let mut data = buf[..info.buffer_size()].to_vec();
    data.chunks_exact_mut(4).for_each(|px| px.rotate_right(1)); // RGBA -> ARGB
    ksni::Icon {
        width: info.width as i32,
        height: info.height as i32,
        data,
    }
}

static IDLE: LazyLock<ksni::Icon> =
    LazyLock::new(|| icon(include_bytes!("../../src-tauri/icons-tray/idle.png")));
static RECORDING: LazyLock<ksni::Icon> =
    LazyLock::new(|| icon(include_bytes!("../../src-tauri/icons-tray/recording.png")));

impl ksni::Tray for EarsTray {
    fn id(&self) -> String {
        crate::APP_ID.into()
    }
    fn title(&self) -> String {
        "ears".into()
    }
    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        vec![if self.recording { &*RECORDING } else { &*IDLE }.clone()]
    }
    fn tool_tip(&self) -> ksni::ToolTip {
        ksni::ToolTip {
            title: if self.recording { "ears - recording" } else { "ears - click to record" }.into(),
            ..Default::default()
        }
    }
    // Left click.
    fn activate(&mut self, _x: i32, _y: i32) {
        let _ = self.tx.try_send(TrayMsg::Toggle);
    }
    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        use ksni::menu::*;
        let send = |msg: fn() -> TrayMsg| -> Box<dyn Fn(&mut Self) + Send> {
            Box::new(move |t: &mut Self| {
                let _ = t.tx.try_send(msg());
            })
        };
        vec![
            StandardItem {
                label: if self.recording { "Stop Recording" } else { "Start Recording" }.into(),
                activate: send(|| TrayMsg::Toggle),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: "Settings".into(),
                activate: send(|| TrayMsg::Show),
                ..Default::default()
            }
            .into(),
            MenuItem::Separator,
            StandardItem {
                label: "Quit".into(),
                activate: send(|| TrayMsg::Quit),
                ..Default::default()
            }
            .into(),
        ]
    }
}
