# Shis editor tools — experimental fork

- Select an image, video or text clip and apply effects in the inspector's Effects tab. The library still adds effect layers.
- For image/video clips, visual crop: C, then adjust handles or choose an aspect ratio. Enter accepts; Escape exits crop editing. Reset removes the crop. Backported from upstream Concat: `af3a05c757ceda61499b1ad0ab62b26c9e3a7406`, `488948d97f8d1c1cca59b4006b6415c2d167463b`, `f6c880ea9b17ef043907dbe36fa445745a576aab`.
- Right-click a reference image or video clip and copy framing. Select destination clips and paste framing to selection. Copies zoom and X/Y offset only, leaves other properties unchanged, skips locked tracks and clips with animated zoom/position. Different crop or source dimensions may produce different visible edges.
- Apply **Shis - Esquinas redondeadas** to an individual clip. Radius is a percentage of its shorter dimension; transparency is preserved.
- Caption placement: set Bottom, Center or Top in the Captions panel before generating/importing subtitles; the choice is remembered. After generation, drag any caption to the exact X/Y you want and right-click it in the timeline. Match position on the caption track or across the current timeline. Only X/Y of eligible subtitle clips changes; locked tracks and animated positions are skipped. One undo step.
- Target tracking (beta) is integrated; existing blurred background controls are unchanged.

Keep a separate copy of important projects before trying the experimental build. This is an unsigned portable Windows build; close other Concat instances before launching it.

License: see LICENSE and THIRD_PARTY_NOTICES.md.

## Precision tools

- Right-click an image/video on the timeline or in the preview and open its clip Effects or Shis category. Shis cards from the left library are no longer allowed to add a global effect layer. Remove any previously created effect layers manually.
- Before generating subtitles, use Choose with mouse and click the preview to select the exact centre point. The X/Y position is remembered, and both axes are applied to the newly generated caption clips in one history gesture.
- Undo and redo remember the edit position and reveal the affected clip horizontally and vertically where possible. If the original time is outside the restored clip, jump to its start.

## Tracking beta

Set your camera zoom first. Right-click an unlocked video on a timeline and choose Follow target (beta). The monitor seeks to the first frame; drag a small box around a textured target, or click. This uses classical forward/backward optical flow with appearance checks, no model downloads. The camera maintains the existing crop/zoom and writes X/Y keyframes to centre the target. If confidence is lost, it stops and reports a partial track, rather than guessing for the remaining clip. Reversed/variable-speed, stabilized, and already animated transforms are not supported. Very small, flat or occluded targets may lose tracking; insufficient zoom can expose empty edges. Esc cancels a running job. Review the result before exporting.

## Refined editing update

- Target tracking starts from the currently visible frame inside the selected video; choose another clear frame if necessary. It analyzes both directions, with one-second reverse decode windows to limit memory. The camera keys reference the selected anchor. If tracking loses detail the result remains partial; manual correction may be needed.
- Right-click a video or image on the timeline or preview to toggle its individual lock. Locked clips refuse direct edits and indirect magnetic changes. The lock is view state for the current project session (not saved to the project file). Timeline lock indicators remain clickable by right-click. Undo/redo remain explicit history operations.
- Effect picker uses the original catalogue stills when available, and icon fallback for audio or unavailable art.
- Captions: Position visually shows a preview-only Texto sample, draggable with resize/rotation handles. Done positioning stores its placement and transform; generated/imported subtitle clips inherit them. The sample is illustrative and not a literal preview of every style or line of caption text. It is not a timeline clip and is not exported.

## Shis Studio Effects

17 original GPU shader effects, adjustable and keyframeable: Foco cinematográfico, Enfoque miniatura, Líneas de velocidad manga, Onda de choque, Cómic entintado, Contorno neón PNG, Sombra flotante PNG, Lámina holográfica, Destellos de diamante, Bokeh flotante, Tarjeta 3D oscilante, Entrada elástica, Avatar circular, Marco de cristal, Estela gráfica, Borde de papel rasgado, HUD de objetivo. All are local procedural effects, not AI or copied proprietary presets. PNG silhouette effects need transparent margins; the graphical trail samples the current image (not time history). The tracking log records target selection, decode anchor, progress, loss, and keyframe application. The new effect test loads and validates every manifest and shader before Windows packaging.
