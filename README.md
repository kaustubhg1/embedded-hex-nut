# Embedded Hex Nut for SolidCraft

Add captive hex-nut pockets to 3D-printed parts. The plugin places a hexagonal pocket inside an existing through-hole and tapers the roof back to the screw bore at an adjustable angle. Pause the print, insert the nut, and resume to trap it in the part.

## Install

1. Download `embedded-hex-nut-1.1.0.zip` from [GitHub Releases](https://github.com/kaustubhg1/embedded-hex-nut/releases).
2. In SolidCraft, open **Preferences → Plugins → Install plugin…** and select the ZIP.

Version 1.1.0 was verified with SolidCraft 0.56.0. It requires no folder or network permissions.

## Add a nut pocket

1. Open an editable solid and run **Embedded Hex Nut → add-pockets** from the Plugins menu.
2. Select one circular rim per through-hole. Pick the rim that will face up on the print bed.
3. Enter your nut dimensions and clearances in millimetres. You can apply the same settings to up to 12 holes at once.
4. In your slicer, add a pause after the last full-width hex layer and before the roof starts to narrow. Seat the nuts flush in their pockets, then resume printing.

The plugin supports straight, unchamfered through-holes with full circular rims and flat entry and exit faces. It adds standard sketch and cut features to the SolidCraft timeline.

## Dimensions and clearances

| Setting | What it controls |
| --- | --- |
| Width Across Flats (AF) | Distance between opposite flats of the nut. |
| Nut thickness | Height of the nut from face to face. |
| Outer Edge Clearance | Total extra width across the pocket flats. |
| Thickness clearance | Total extra depth for the nut. |
| Nut Depth from Rim | Straight bore length from the selected rim to the inner chamfer. |
| Inner Chamfer Angle | Angle from the flat print layer, from 15° to 75°. The default is 45°. |
| Minimum Bottom Wall | Minimum material depth from the bottom of the pocket to the opposite rim. |
| Rim chamfer | Optional edge break at both screw-hole entrances. Use zero for sharp rims. |

For an M3 nut measuring **5.5 × 2.3 mm**, the default clearances of **0.4 mm across flats** and **0.2 mm in thickness** produce a **5.9 × 2.5 mm** pocket. Measure your hardware before choosing clearances.

## Examples

### Captive nut cutaway

![Cross-section of a printed part showing the hex nut seated under the tapered pocket roof](captive-nut-cutaway.png)

### Pause and insert

![Open hex pocket at the insertion layer with the nut positioned above it](pause-and-insert.png)

### 45° and 60° inner chamfers

![Side-by-side pocket cross-sections showing the difference between 45° and 60° inner chamfers](inner-chamfer-angles.png)

Open **Parameter diagram** in the plugin dialog for labeled cross-section and across-flats views.

See [Build from source](BUILD.md) for build and test commands.
