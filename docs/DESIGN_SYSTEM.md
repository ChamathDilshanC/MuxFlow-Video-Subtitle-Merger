# MuxFlow Design System

## Status

This document records the implemented initial UI direction and the still-proposed interaction details for MuxFlow.

## Brand Mark

The MuxFlow mark combines a video/play glyph with subtitle-track lines in the dark navy and mint palette. The canonical SVG is `../public/muxflow-logo.svg`; it is used in the README, browser favicon, desktop title bar, Windows executable icon, and NSIS installer artwork. Generated Windows icon and installer images live in `../src-tauri/icons/`. The mark incorporates Iconoir's MIT-licensed `media-video` glyph; attribution is in `../THIRD_PARTY_NOTICES.md`.

## Product Principles

- Professional restrained desktop utility
- Clear video-to-subtitle workflow
- Text and icons communicate state
- Native controls are preferred where practical
- Primary actions remain visible
- Accessible, keyboard-operable alternatives replace drag-only interactions

## Color Tokens

| Purpose | Token | Value |
|---|---|---|
| Background | `background` | `#0D1016` |
| Panel | `panel` | `#151A22` |
| Elevated surface | `surface` | `#1B2330` |
| Primary text | `text-primary` | `#F3F5F9` |
| Secondary text | `text-secondary` | `#9AA4B3` |
| Action accent | `accent-mint` | `#4DE1B0` |
| Information | `accent-blue` | `#78A9FF` |
| Warning | `accent-amber` | `#F7BE62` |
| Failure | `accent-coral` | `#F67C83` |

## Typography

- Preferred font: Inter
- Windows fallback: Segoe UI
- Episode codes and tabular values: monospaced/tabular styling
- Avoid oversized marketing-style headings

## Shape and Motion

- Corners: 10-14px
- Lightweight borders
- Restrained elevation
- Transitions: approximately 100-180ms
- Respect the system reduced-motion preference

## Layout

- 1440x900 primary design
- Adapt to 1280x720 and smaller resizable windows
- Two equal import panels on wide desktop layouts
- Stack import panels clearly on narrow layouts
- Sticky output and merge footer
- Pair review remains the source of truth

## Status Language

| Status | Required presentation |
|---|---|
| Matched | Explicit success label plus unique episode evidence |
| Needs review | Warning label and review action |
| Unmatched video | Missing-subtitle state and choose action |
| Unused subtitle | Assignment or remove action |
| Conflict | Conflict explanation and resolution action |
| Unsupported | Explainable reason and replace or exclude action |

## Components

- Native file and folder dialogs
- Drag-and-drop zones with button alternatives
- Selectable file rows
- Natural-sort episode lists
- Pair review list
- Queue progress rows
- Retry rows that retain the previous failure detail until a successful retry
- Output folder picker
- Settings controls
- Accessible modal dialogs
- Failure detail panels

## Component States

Each interactive component should support:

- Default
- Hover
- Focus
- Selected
- Disabled
- Loading
- Success
- Warning
- Error
- Empty

Queue rows retain completed jobs when failures are retried. A retry displays the previous failure message until the job succeeds or fails again.

## Accessibility

- Visible keyboard focus
- Logical Tab and Shift+Tab order
- ARIA labels for icon and status controls
- Text labels alongside state colors
- Escape closes dialogs
- Reduced-motion support
- Contrast suitable for dark surfaces

## Keyboard Shortcuts

| Shortcut | Action |
|---|---|
| Ctrl+O | Add videos |
| Ctrl+Shift+O | Add subtitles |
| Ctrl+Enter | Merge ready jobs |
| Delete | Remove selection |
| Escape | Close modal |
