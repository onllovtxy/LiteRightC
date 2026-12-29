use resvg::tiny_skia::{PixmapMut, Transform};
use resvg::usvg::{Options, Tree};

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum QuickAction {
    Paste,
    SplitRight,
    SplitDown,
    ClosePane,
    MoreMenu,
}

impl QuickAction {
    pub fn tooltip(self) -> &'static str {
        match self {
            QuickAction::Paste => "粘贴",
            QuickAction::SplitRight => "左右拆分",
            QuickAction::SplitDown => "上下拆分",
            QuickAction::ClosePane => "关闭当前窗格",
            QuickAction::MoreMenu => "更多",
        }
    }
}

pub fn render_action_icon(
    action: QuickAction,
    dark: bool,
    danger_hover: bool,
    pixmap: &mut PixmapMut,
    x: f32,
    y: f32,
    size_px: f32,
) {
    let svg = build_svg(action, dark, danger_hover);
    let opts = Options::default();
    if let Ok(tree) = Tree::from_str(&svg, &opts) {
        let tree_size = tree.size();
        let sx = size_px / tree_size.width();
        let sy = size_px / tree_size.height();
        let transform = Transform::from_scale(sx, sy).post_translate(x, y);
        resvg::render(&tree, transform, pixmap);
    }
}

fn build_svg(action: QuickAction, dark: bool, danger_hover: bool) -> String {
    let stroke = if danger_hover {
        if dark { "#F38BA8" } else { "#D20F39" }
    } else if dark {
        "#E2E6F5"
    } else {
        "#2B2F3A"
    };

    match action {
        // User-provided Paste SVG (hollow interior, matched to Lucide stroke tone)
        QuickAction::Paste => {
            format!(
                r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1024 1024" width="1024" height="1024">
  <path d="M750.3 961.7H173.7c-42.5 0-77.1-34.6-77.1-77.1V240.9c0-42.5 34.6-77.1 77.1-77.1h576.6c42.5 0 77.1 34.6 77.1 77.1v643.7c0 42.5-34.6 77.1-77.1 77.1zM173.7 210.8c-16.6 0-30.2 13.5-30.2 30.2v643.7c0 16.6 13.5 30.2 30.2 30.2h576.6c16.6 0 30.2-13.5 30.2-30.2V240.9c0-16.6-13.5-30.2-30.2-30.2H173.7z" fill="{stroke}"/>
  <path d="M850.9 861.2v-46.9c5.1 0 10-1.2 14.5-3.7l22.6 41.2c-11.4 6.1-24.2 9.4-37.1 9.4zM927.7 790.9l-46.8-4c0.1-0.9 0.1-1.9 0.1-2.8v-47.7h47v47.7c0 2.3-0.1 4.5-0.3 6.8z m0.3-107.2h-46.9v-52.6H928v52.6z m0-105.1h-46.9V526H928v52.6z m0-105.1h-46.9v-52.6H928v52.6z m0-105.1h-46.9v-52.6H928v52.6z m0-105.2h-46.9v-52.6H928v52.6z m0-105.1h-46.9v-17.7c0-6.7-2.1-13-6.1-18.2l37.4-28.4c10.3 13.5 15.7 29.6 15.7 46.6v17.7z m-656.4-47.8l-4-46.8c2.2-0.2 4.4-0.3 6.7-0.3h47.9v46.9h-47.9c-1 0.1-1.9 0.1-2.7 0.2z m576.2-0.1h-52.6V63.3h52.6v46.9z m-105.1 0h-52.6V63.3h52.6v46.9z m-105.2 0H585V63.3h52.6v46.9z m-105.1 0h-52.6V63.3h52.6v46.9z m-105.1 0h-52.6V63.3h52.6v46.9zM244.1 140.4h-46.9c0-12.9 3.3-25.7 9.4-37l41.2 22.5c-2.5 4.5-3.7 9.3-3.7 14.5z" fill="{stroke}"/>
</svg>"##
            )
        }
        // Lucide: square-split-horizontal (左右拆分)
        QuickAction::SplitRight => format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24" fill="none" stroke="{stroke}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
  <path d="M8 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h3"/>
  <path d="M16 3h3a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2h-3"/>
  <path d="M12 2v20"/>
</svg>"##
        ),
        // Lucide: square-split-vertical (上下拆分)
        QuickAction::SplitDown => format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24" fill="none" stroke="{stroke}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
  <path d="M3 8V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2v3"/>
  <path d="M21 16v3a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-3"/>
  <path d="M2 12h20"/>
</svg>"##
        ),
        // Lucide: x (关闭当前窗格)
        QuickAction::ClosePane => format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24" fill="none" stroke="{stroke}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
  <path d="M18 6 6 18"/>
  <path d="m6 6 12 12"/>
</svg>"##
        ),
        // Lucide: ellipsis (更多)
        QuickAction::MoreMenu => format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24" fill="{stroke}">
  <circle cx="5" cy="12" r="1.5"/>
  <circle cx="12" cy="12" r="1.5"/>
  <circle cx="19" cy="12" r="1.5"/>
</svg>"##
        ),
    }
}
