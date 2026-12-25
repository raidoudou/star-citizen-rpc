# Rich Presence Cropper

A small desktop tool for cropping a batch of images into squares, one image at a time. It exports every crop at the same size, ready to use.

It was built for the images of the Star Citizen Rich Presence, but works for any image. It lives here for now and is meant to move to its own repository later.

![The cropper: a landscape with a square frame around a planet, the result on the right with its name and format, and the strip of eight images under it](docs/screenshot.png)

The interface is in French for now.

## How it works

1. Open one or more images, or a whole folder, subfolders included. You can also drag and drop them onto the window.
2. Each image is shown with a square frame:
   - drag the frame to move it;
   - drag a corner or turn the mouse wheel to resize it;
   - click outside the frame to centre it there.
3. Give the image a name, then press **Enter**. The next image opens at once while the crop is saved in the background.
4. Press **Esc** to finish early. A summary lists everything that was saved, with buttons to open the `output` folder or copy its path.

When the folder has subfolders, you first choose which ones to crop. The strip under the image shows the whole batch: click a thumbnail to jump to it (✓ saved, – skipped, ! to replace). The search field next to it (**Ctrl+F**) filters the thumbnails by file name, name or folder; **Enter** opens the first match.

You can close the app at any time. When you open the same images again, it resumes at the first one left, even if the `output` folder was emptied since. An image that was replaced by a newer file counts as not done. **Repartir de zéro** forgets the earlier work; it never deletes exported files.

Once a crop is saved and you move on, its source image goes to the recycle bin, so the source folder only holds what is left to do. Going back to the image takes it out of the bin again. Untick **Mettre l'original à la corbeille après validation** to keep the sources. The summary has a button for the originals saved earlier that are still in the folder.

To get rid of a source image, press **Delete** or click **Supprimer l'image**: it goes to the recycle bin, never deleted for good, and the next image opens. **Ctrl+Z** takes it back. The summary counts them.

Every crop is saved as a **1024×1024** image in an `output` folder next to the source images. You can pick another folder at the bottom of the side panel.

When you open a folder, its subfolders are recreated in the output: `ships/carrack.png` is saved in `output/ships/`. Folders named `output` are skipped, so finished crops are never opened again.

### Names

- **Final name:** this is the file name as it will be used. It is written in lowercase, without accents, with `_` instead of spaces, for example `anvl_carrack`. By default it is taken from the source file name.
- **Description:** use this when you don't know the final name yet. Write what the image shows. The file is saved as `TMP_<description>` so it can be renamed later.

If you leave the name empty, the original file name is kept (cleaned the same way).

Known names of the RPC are suggested while you type (↑ ↓ to choose, Enter to accept). They come from `data/sc-rpc-data.json` when the tool is built.

If a name is already taken in the output folder, the file gets a number (`_2`, `_3`, …) so nothing is overwritten. If you go back to an image you already saved and save it again, the earlier file is replaced.

### Extra images

A name can have several images: the main one, `anvl_carrack.jpg`, and extra ones, `anvl_carrack-2.jpg`, `anvl_carrack-3.jpg`, … (a dash, then a number from 2). The RPC picks one of them.

Tick **Image supplémentaire** (**E**) and type the name as usual: the crop is saved under the next free number, and the main image is left alone. The line under the checkbox shows the file name it will get. A number counts as taken when:

- a file with that name is in the same output folder, in any format;
- another image you cropped got it, even if the `output` folder was emptied since;
- it is listed under `images` in `data/sc-rpc-data.json` (read when the tool is built).

The tick is for the image on screen only; the next image starts unticked. Saving the same image again keeps its number. It has no effect on a description (`TMP_…`).

With **Même image aussi pour**, each name gets its own next free number. An extra image marked **À remplacer** gives its number to the image that replaces it.

In the suggestions, extra images are not listed as names: the name says how many images it already has.

### One image for several ships

Under **Même image aussi pour**, add the other names the image is for (**L**): the crop is saved once per name. When you click suggestions, the list stays open so you can add several variants in a row. If you save the image again without one of the names, that file is removed.

### Same images as another ship

When a ship looks the same as another one (a variant, for example), press **I** or click **Mêmes images que…** and choose that other ship. All its images, main and extra, are copied under the current name, and the image on screen counts as done.

The two ships stay linked, even after a restart:

- every image you save later for the first ship is also saved for the linked one. The names are shown under **Aussi pour les vaisseaux liés**, where **délier** ends the link;
- saving one of the first ship's images again updates its copy, as long as both are in the same output subfolder.

Give the linked ship a main image of its own to end the link too; its copies are then removed. An extra image is added to the ones it shares. Every ship that has an image is offered: the ones in the output folder, and the ones the RPC already has (`assets/game/ships`, in the repository the tool was built from). A main image the linked ship already had in the output folder is replaced.

### Images to replace

Press **M** or click **À remplacer** when an image isn't good enough. It keeps its name, and any crop already exported stays in place for now. The start screen and the **À remplacer** button at the top list these images, all folders together, even after a restart. **Choisir une image** opens a new picture under the same names; saving it replaces the exported files and takes the image off the list. The old source image is not deleted.

### Format

- **Auto:** saves as PNG when the crop has transparent pixels, and as JPG (quality 90) otherwise.
- **JPG / PNG:** forces one format. When a JPG is made from an image with transparency, the transparent areas become black.

The **round guide** (**C**) shows the circle Discord crops logos to.

### Keys

| Key | Action |
|---|---|
| Enter | save and go to the next image |
| Mouse wheel, `+` `-` | resize the frame (hold Shift for small steps) |
| ← / → or `S` | previous image / skip this one (the arrows also work in the name field, until you change the name) |
| Ctrl+Z | take back the last deleted image |
| `N` | edit the name |
| `L` | add another name for the same image |
| `I` | take all the images of another ship |
| `E` | save as an extra image of the name (`name-2`, `name-3`, …) |
| Ctrl+F | search the batch |
| `M` | mark the image as to replace, or take the mark off |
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
