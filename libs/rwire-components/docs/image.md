---
title: Image
description: Responsive image with object-fit and aspect ratio options
order: 309
component: image
---

## Import

```rust
use rwire_components::{Image, ImageFit};
```

## Usage

```rust
Image::new("/photos/hero.jpg")
    .alt("Hero banner")
    .fit(ImageFit::Cover)
    .full_width()
    .build()
```

## Object Fit

```rust
Image::new("/img.jpg").fit(ImageFit::Cover).build()   // crop to fill (default)
Image::new("/img.jpg").fit(ImageFit::Contain).build()  // letterbox
Image::new("/img.jpg").fit(ImageFit::Fill).build()     // stretch
Image::new("/img.jpg").fit(ImageFit::None).build()     // no resizing
```

## Options

```rust
Image::new("/photo.jpg")
    .alt("Description")   // alt text
    .rounded()             // border-radius
    .full_width()          // 100% width
    .build()
```

## Aspect Ratio

```rust
Image::new("/img.jpg").aspect_square().build()  // 1:1
Image::new("/img.jpg").aspect_video().build()   // 16:9
```

## Accessibility

- Always set `.alt()` for meaningful images
- Decorative images should use an empty alt: `.alt("")`
- Renders a native `<img>` element
