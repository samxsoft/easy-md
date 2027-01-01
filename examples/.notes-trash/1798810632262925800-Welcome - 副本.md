# Welcome to Easy MD

![Easy MD](media.assets/easy-md-icon.png)

Welcome to the **Easy MD** sample workspace! Open this `examples` folder in Easy MD (`Ctrl+Shift+O`) to explore live Markdown editing, folder cards, local images, document themes, and read-only PDF preview.

## Quick Checklist

- [x] Open the `examples` folder in Easy MD
- [ ] Switch between **Edit**, **Source**, and **Preview** modes in the top toolbar
- [ ] Try switching Markdown themes (**Paper**, **Warm**, **Night**, **Sage**, **GitHub**, **Slate**) from the bottom bar
- [ ] Hover the right-side outline rail or pin it as a side panel
- [ ] Open `Reference/Easy-MD-Quick-Guide.pdf` to test read-only PDF preview

## Inline Image & Cover Preview

Easy MD uses the first heading, excerpt, and image in a document to render rich folder and document cards in the gallery view.

![Cover Preview](media.assets/cover-preview.png)

## Tables

Click any cell in **Edit** mode to edit visually, or add rows and columns directly:

| Feature | Shortcut | Mode |
| :--- | :--- | :--- |
| Save | `Ctrl+S` | Editor |
| Find & Replace | `Ctrl+F` | Editor |
| Workspace Search | `Ctrl+K` | Gallery |
| Toggle Sidebar | `Ctrl+1` | Global |

## Code, Math & Diagrams

```rust
fn main() {
    println!("Hello from Easy MD!");
}
```

$$
E = mc^2, \quad \int_{0}^{\infty} e^{-x^2}\,dx = \frac{\sqrt{\pi}}{2}
$$

```mermaid
flowchart LR
    A[Local Folder] --> B[Easy MD]
    B --> C[Live Edit & Themes]
    B --> D[Export HTML / PDF]
```
