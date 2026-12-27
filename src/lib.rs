//! Block Overlay 4.0.3 的 NCLR/Horizon 移植：给准星指着的方块画描边 / 覆盖。
//!
//! 原版是 1.8.9 Forge 的客户端模组（Aycy），这里保持模组名与 id（`blockoverlay`）：
//!   * 渲染模式：隐藏原版 / 原版描边 / 侧面覆盖 / 实心填充；
//!   * 颜色模式：静态 / 上下渐变 / 呼吸 / 彩虹，主次两色；
//!   * 不透明度、描边粗细、穿墙可见、跳过花草、屏障也描、按真实形状；
//!   * 功能菜单：**按右 Ctrl 打开**（键位可在 设置 > 控制 里改）。

mod hotkey;
mod menu;
mod menu_data;
mod overlay;

use mod_api::{
    BlockHighlightEvent, ClientHost, ClientTickPreEvent, Flow, GuiRenderPostEvent, Hooks,
    KeyConflictContext, KeyRegistration, Registrar, RegistrationContext,
    ScreenMouseButtonPressedPreEvent, ScreenMouseButtonReleasedPreEvent,
    ScreenMouseDraggedPreEvent, ScreenMouseScrolledPreEvent, ScreenRenderPostEvent,
    SubmitCustomGeometryEvent, TouchInputEvent,
};

use menu_data::MOD_ID;

use mod_api::InputKeyEvent;

#[derive(Default)]
pub struct BlockOverlay;

#[mod_api::horizon_mod]
impl Hooks for BlockOverlay {
    fn register(&self, registrar: &mut dyn Registrar, _cx: &RegistrationContext) {
        registrar.register_key_mapping(
            KeyRegistration::new("menu", "key.keyboard.right.control")
                .label("打开方块描边设置")
                .category("方块描边")
                .context(KeyConflictContext::InGame),
        );
        for row in menu_data::ROWS {
            let _ = registrar.register_setting(menu::spec_of(row));
        }
    }

    fn input_key(&self, host: &mut dyn ClientHost, event: &mut InputKeyEvent<'_>) {
        // 开着界面（聊天、背包…）时不吃按键，免得打字打一半把菜单弹出来
        if !host.on(MOD_ID) || !host.playing() || host.mod_screen().is_some() || host.screen_title().is_some() {
            return;
        }
        if hotkey::fires(host, event) {
            menu::open_force(host);
        }
    }

    fn client_tick_pre(&self, host: &mut dyn ClientHost, _event: &mut ClientTickPreEvent) {
        if !host.on(MOD_ID) {
            return;
        }
        menu::tick(host);
        overlay::update(host);
        if host.playing() && hotkey::fixed(host).is_none() && host.consume_click(MOD_ID, "menu") {
            menu::open(host);
        }
    }

    fn block_highlight(&self, host: &dyn ClientHost, _event: &mut BlockHighlightEvent) -> Flow {
        if overlay::cancels_vanilla(host) {
            Flow::Cancel
        } else {
            Flow::Continue
        }
    }

    fn submit_custom_geometry(
        &self,
        host: &dyn ClientHost,
        event: &mut SubmitCustomGeometryEvent<'_>,
    ) {
        overlay::draw(host, event);
    }

    fn gui_render_post(&self, _host: &dyn ClientHost, _event: &mut GuiRenderPostEvent<'_>) {}

    fn screen_render_post(&self, host: &dyn ClientHost, event: &mut ScreenRenderPostEvent<'_>) {
        if host.on(MOD_ID) {
            menu::screen_render(host, event);
        }
    }

    fn screen_mouse_button_pressed_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenMouseButtonPressedPreEvent<'_>,
    ) -> Flow {
        menu::screen_press(host, event)
    }

    fn screen_mouse_dragged_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenMouseDraggedPreEvent<'_>,
    ) -> Flow {
        menu::screen_drag(host, event)
    }

    fn screen_mouse_button_released_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenMouseButtonReleasedPreEvent<'_>,
    ) -> Flow {
        menu::screen_release(host, event)
    }

    fn screen_mouse_scrolled_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenMouseScrolledPreEvent<'_>,
    ) -> Flow {
        menu::screen_scroll(host, event)
    }

    fn touch_input(&self, host: &mut dyn ClientHost, event: &mut TouchInputEvent) -> Flow {
        menu::touch(host, event)
    }
}
