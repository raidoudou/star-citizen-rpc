# Rich Presence Cropper

A small desktop tool for cropping a batch of images into squares, one image at a time. It exports every crop at the same size, ready to use.

It was built for the images of the Star Citizen Rich Presence, but works for any image. It lives here for now and is meant to move to its own repository later.

## How it works

1. Open one or more images, or a whole folder. You can also drag and drop them onto the window.
2. Each image is shown with a square frame:
   - drag the frame to move it;
   - drag a corner or turn the mouse wheel to resize it;
   - click outside the frame to centre it there.
3. Give the image a name, then press **Enter**. The crop is saved and the next image opens.
4. Press **Esc** to finish early. A summary lists everything that was saved.

To get rid of a source image, press **Delete** or click **Supprimer l'image**: it goes to the recycle bin, never deleted for good, and the next image opens. The summary counts them.

Every crop is saved as a **1024×1024** image in an `output` folder next to the source images. You can pick another folder at the bottom of the side panel.

### Names

- **Final name:** this is the file name as it will be used. It is written in lowercase, without accents, with `_` instead of spaces, for example `anvl_carrack`. By default it is taken from the source file name.
- **Description:** use this when you don't know the final name yet. Write what the image shows. The file is saved as `TMP_<description>` so it can be renamed later.

If a name is already taken in the output folder, the file gets a number (`_2`, `_3`, …) so nothing is overwritten. If you go back to an image you already saved and save it again, the earlier file is replaced.

### Format

- **Auto:** saves as PNG when the crop has transparent pixels, and as JPG (quality 90) otherwise.
- **JPG / PNG:** forces one format. When a JPG is made from an image with transparency, the transparent areas become black.

The **round guide** (**C**) shows the circle Discord crops logos to.

### Keys

| Key | Action |
|---|---|
| Enter | save and go to the next image |
| Mouse wheel, `+` `-` | resize the frame (hold Shift for small steps) |
| ← / → or `S` | previous image / skip this one |
| `N` | edit the name |
| `T` | switch between final name and description |
| `C` | round guide |
| `R` | frame the whole image again (also: double-click) |
| Delete | send the source image to the recycle bin and go to the next one |
| Esc | leave the name field, or finish |

## Development

You need Rust, Node.js and pnpm.

```powershell
pnpm install
pnpm tauri dev      # run the app
pnpm tauri build    # build the installer
pnpm test           # frontend tests
cd src-tauri; cargo test
```

Built with Tauri 2, Svelte 5 and the `image` crate. Resizing uses Lanczos3, and the EXIF orientation of photos is applied.

## License

MIT
