use tauri::{
    menu::{Menu, MenuItem, SubmenuBuilder, WINDOW_SUBMENU_ID},
    AppHandle, Manager, Wry,
};

pub fn build(app: &AppHandle) -> tauri::Result<Menu<Wry>> {
    let action = |id: &str, text: &str, shortcut: &str| {
        MenuItem::with_id(app, id, text, true, Some(shortcut))
    };
    let application = SubmenuBuilder::new(app, "纸屿")
        .about_with_text("关于纸屿", None)
        .separator()
        .item(&action("settings", "设置…", "CmdOrCtrl+,")?)
        .separator()
        .hide_with_text("隐藏纸屿")
        .hide_others_with_text("隐藏其他")
        .show_all_with_text("显示全部")
        .separator()
        .item(&action("quit", "退出纸屿", "CmdOrCtrl+Q")?)
        .build()?;
    let file = SubmenuBuilder::new(app, "文件")
        .item(&action("new", "新建笔记", "CmdOrCtrl+N")?)
        .item(&action("open", "打开项目…", "CmdOrCtrl+O")?)
        .item(&action("refresh", "重新读取项目", "CmdOrCtrl+R")?)
        .separator()
        .item(&action("save", "保存", "CmdOrCtrl+S")?)
        .item(&action("copy-file", "另存副本…", "CmdOrCtrl+Shift+S")?)
        .separator()
        .close_window_with_text("关闭窗口")
        .build()?;
    let edit = SubmenuBuilder::new(app, "编辑")
        .undo_with_text("撤销")
        .redo_with_text("重做")
        .separator()
        .cut_with_text("剪切")
        .copy_with_text("复制")
        .paste_with_text("粘贴")
        .select_all_with_text("全选")
        .separator()
        .item(&action("search", "搜索当前项目…", "CmdOrCtrl+K")?)
        .build()?;
    let window = SubmenuBuilder::with_id(app, WINDOW_SUBMENU_ID, "窗口")
        .minimize_with_text("最小化")
        .maximize_with_text("缩放")
        .fullscreen_with_text("切换全屏")
        .build()?;
    Menu::with_items(app, &[&application, &file, &edit, &window])
}

pub fn dispatch(app: &AppHandle, event: tauri::menu::MenuEvent) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    match event.id().as_ref() {
        "quit" => {
            let _ = window.close();
        }
        action @ ("new" | "open" | "refresh" | "save" | "copy-file" | "search" | "settings") => {
            let _ = window.eval(format!(
                "window.dispatchEvent(new CustomEvent('paper-menu', {{ detail: '{action}' }}))"
            ));
        }
        _ => {}
    }
}
