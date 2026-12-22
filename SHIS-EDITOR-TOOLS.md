# Shis editor tools — experimental fork

- Select an image, video or text clip and apply effects in the inspector's Effects tab. The library still adds effect layers.
- For image/video clips, visual crop: C, then adjust handles or choose an aspect ratio. Enter accepts; Escape exits crop editing. Reset removes the crop. Backported from upstream Concat: `af3a05c757ceda61499b1ad0ab62b26c9e3a7406`, `488948d97f8d1c1cca59b4006b6415c2d167463b`, `f6c880ea9b17ef043907dbe36fa445745a576aab`.
- Right-click a reference image or video clip and copy framing. Select destination clips and paste framing to selection. Copies zoom and X/Y offset only, leaves other properties unchanged, skips locked tracks and clips with animated zoom/position. Different crop or source dimensions may produce different visible edges.
- Apply **Shis - Esquinas redondeadas** to an individual clip. Radius is a percentage of its shorter dimension; transparency is preserved.
- Caption placement: set Bottom, Center or Top in the Captions panel before generating/importing subtitles; the choice is remembered. After generation, drag any caption to the exact X/Y you want and right-click it in the timeline. Match position on the caption track or across the current timeline. Only X/Y of eligible subtitle clips changes; locked tracks and animated positions are skipped. One undo step.
- Automatic target tracking is not implemented yet. Existing blurred background controls are unchanged.

Keep a separate copy of important projects before trying the experimental build. This is an unsigned portable Windows build; close other Concat instances before launching it.

License: see LICENSE and THIRD_PARTY_NOTICES.md.
