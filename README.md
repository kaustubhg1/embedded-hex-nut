# Embedded Hex Nut for SolidCraft

Add captive hex-nut pockets to 3D-printed parts. The plugin places a hexagonal pocket inside an existing through-hole and tapers the roof at 45° back to the screw bore. Pause the print, insert the nut, and resume to trap it in the part.

## Install

1. Download `embedded-hex-nut-1.0.1.zip` from [GitHub Releases](https://github.com/kaustubhg1/embedded-hex-nut/releases).
2. In SolidCraft, open **Preferences → Plugins → Install plugin…** and select the ZIP.

Version 1.0.1 was verified with SolidCraft 0.56.0. It requires no folder or network permissions.

## Add a nut pocket

1. Open an editable solid and run **Embedded Hex Nut → add-pockets** from the Plugins menu.
2. Select one circular rim per through-hole. Pick the rim that will face up on the print bed.
3. Enter your nut dimensions and clearances in millimetres. You can apply the same settings to up to 12 holes at once.
4. In your slicer, add a pause after the last full-width hex layer and before the roof starts to narrow. Seat the nuts flush in their pockets, then resume printing.

The plugin supports straight, unchamfered through-holes with full circular rims and flat entry and exit faces. It adds standard sketch and cut features to the SolidCraft timeline.

## Dimensions and clearances

| Setting | What it controls |
| --- | --- |
| Nut across flats | Distance between opposite flats of the nut. |
| Nut thickness | Height of the nut from face to face. |
| Across-flats clearance | Total extra width across the pocket flats. |
| Thickness clearance | Total extra depth for the nut. |
| Top wall | Straight bore length from the selected rim to the tapered roof. |
| Minimum bottom wall | Minimum material depth from the bottom of the pocket to the opposite rim. |
| Rim chamfer | Optional edge break at both screw-hole entrances. Use zero for sharp rims. |

For an M3 nut measuring **5.5 × 2.3 mm**, the default clearances of **0.4 mm across flats** and **0.2 mm in thickness** produce a **5.9 × 2.5 mm** pocket. Measure your hardware before choosing clearances.
