# 0009: The storyboard canvas: what it reads, how it lays out, what a click does

**Status:** accepted, 2026-12-14 (I7). For the reviewer: the click behaviour departs from plan 7.7's words (refinement Q-6).

## Context

Plan 7.7 asks for a read-only canvas at three levels (App → Feature → Screen), computed by the IDE (layered graph per
feature, orthogonal routing, parallel links aggregated), positions kept outside the project, filters, a minimap, Fit,
and "click a screen or a link: reveal the element in the IR view and open Connections". It must stay usable with 10
features and 50 screens. The engine serves the IR only as YAML text (F-23), and the inspector's Connections tab has no
projection behind it.

## Decision

1. **Model from the YAML the engine serves.** `ide-core::storyboard` reads the composition and every feature with
   `ir.read`, converts the YAML to JSON with the same parser as the IR view, and builds `ide_canvas::Story`. Every datum
   read that way is listed in F-23. What cannot be drawn is never guessed: a route to a screen that does not exist is
   dropped and named; a composed feature the project does not hold is an empty cluster, named; an IR whose `ir.check`
   fails is drawn as far as it reads, with the engine's first error said.
2. **`ide-canvas` holds no toolkit.** It lays out, routes, culls and hit-tests, and gives the window a list of shapes
   (rectangles, text, orthogonal paths). The window draws them as positioned elements, as the S1 probe did.
3. **Layout.** Per feature: layers by distance from the entries along the routes (screens no entry reaches start new
   searches), order in a layer by the barycentre of predecessors (two sweeps), each layer centred. Links: one per ordered
   pair of screens, "N links" when parallel; forward links between layers, back links in lanes below every node, links in
   one column on the right. App level: each feature a cluster of small cards, clusters packed in rows about as wide as the
   whole is tall, the app's start on the left. No node overlaps by construction; a screen the person moved is taken as
   given.
4. **A click selects; a double click goes down a level.** The selection and its connections (routes in and out, links
   between features, states, scenarios) are said in a panel beside the canvas, with **Reveal in IR view**, which opens the
   IR view on the element's line (the `ir.edit` address, as in I4). Revealing on every click would leave the canvas at the
   first click and make the three levels unusable; the panel stands in for "open Connections" until a connections
   projection exists.
5. **Positions** a person drags at the feature level are kept in the IDE's data folder by project root and IR id
   (F-24 for a project-level place), with Reset layout.
6. **Measuring.** `SHERPA_IDE_CANVAS_BENCH=<features>x<screens>[@fit]` replaces the story with a synthetic one (never the
   project's), sways the camera for six seconds and prints frame times and shapes drawn per frame.

## Alternatives refused

- **Reveal on single click** (the plan's words): see 4.
- **Drawing with low-level paths and shaped text**: more code for the same frame times; the probe's approach holds
  120 fps with every wireframe of the 50-screen project in view.
- **Laying out with a general graph library**: no crate in the lock does layered layout with orthogonal routing; the
  graphs are small (tens of nodes per feature).
