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
        // Hollow Paste icon redrawn on Lucide's exact 24x24 / stroke-width=2 grid
        QuickAction::Paste => {
            format!(
                r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24" fill="none" stroke="{stroke}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
  <rect x="3" y="6.5" width="14" height="14.5" rx="2"/>
  <path d="M7 3.5a2 2 0 0 1 1.5-.5" />
  <path d="M11.8 3h1.4" />
  <path d="M16.5 3h2.5a2 2 0 0 1 2 2" />
  <path d="M21 8.4v1.5" />
  <path d="M21 13.2v1.5" />
  <path d="M20.5 17.6a2 2 0 0 1-1.5.6" />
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
