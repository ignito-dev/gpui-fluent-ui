import * as React from 'react';
import {
  Carousel, CarouselCard, CarouselNav, CarouselNavButton, CarouselNavContainer, CarouselNavImageButton,
  CarouselSlider, CarouselViewport, Image,
} from '@fluentui/react-components';
import { CoreCase as Case, Group } from '../shell.jsx';
import { forceFor } from '../force.js';
import picture from '../assets/test-picture.png';

/* Carousel. A row of cards that shows one page at a time, with a navigation
 * of dots and previous and next buttons under it or over it.
 *
 * The whole carousels are composed as Fluent's stories compose them (Default,
 * Appearance, ImageSlideshow, AlignmentAndWhitespace), with the shared test
 * picture on every card in place of the stories' photographs and none of
 * their sample text. Every frame is settled: the slide is embla's physics,
 * not a CSS transition, and is not captured.
 *
 * The controls are cases of their own: a navigation dot in each appearance,
 * selected or not, in each state; an image dot; the previous and next buttons
 * in each state and disabled; the autoplay toggle off and on. Each is the
 * case element inside a navigation (and, for the buttons, a carousel) of its
 * own, so its selection and its disabled state are Fluent's own. */

const LAYOUTS = ['inline', 'inline-wide', 'overlay', 'overlay-wide', 'overlay-expanded'];
const APPEARANCES = ['neutral', 'brand'];
const DOT_STATES = ['rest', 'hover', 'pressed', 'focus'];
const BUTTON_STATES = ['rest', 'hover', 'pressed', 'focus', 'disabled'];
const AUTOPLAY_STATES = { off: ['rest', 'hover', 'pressed', 'focus'], on: ['rest', 'hover'] };
const ALIGNS = [['start', 'start', true], ['center', 'center', true], ['end', 'end', true], ['center-contained', 'center', false]];

// The test picture is 320 by 240. Every box below draws it at a scale of
// 1.25, 1 or 0.5 so that its edges land on whole pixels.
const CARD = { width: 400, height: 300 };
const SLIDES = 6;

const force = (state) => forceFor('self', state, { ringPad: 0 }).root;

/** One banner card, as the Default story's BannerCard without its text. */
function bannerCard(index) {
  return (
    <CarouselCard
      key={index}
      style={{ height: CARD.height, position: 'relative' }}
      aria-label={`${index + 1} of ${SLIDES}`}
      data-part={index === 0 ? 'card1' : undefined}
    >
      <Image fit="cover" src={picture} role="presentation" data-part={index === 0 ? 'picture1' : undefined} />
    </CarouselCard>
  );
}

const announcement = (index, total) => `Carousel slide ${index + 1} of ${total}`;

/** The Default story (and, elevated, the Appearance story) with another layout. */
function banner(name, { layout = 'inline', appearance } = {}) {
  // The elevated root has a margin and a padding of 16px on every side.
  const width = appearance === 'elevated' ? CARD.width + 64 : CARD.width;
  return (
    <Case key={name} name={name}>
      <div style={{ width }}>
        <Carousel data-case={name} groupSize={1} circular appearance={appearance} announcement={announcement}>
          <CarouselViewport data-part="viewport">
            <CarouselSlider data-part="slider">
              {Array.from({ length: SLIDES }, (_, index) => bannerCard(index))}
            </CarouselSlider>
          </CarouselViewport>
          <CarouselNavContainer
            data-part="navContainer"
            layout={layout}
            autoplay={{ 'data-part': 'autoplay' }}
            prev={{ 'data-part': 'prev' }}
            next={{ 'data-part': 'next' }}
            autoplayTooltip={{ content: 'Autoplay', relationship: 'label' }}
            nextTooltip={{ content: 'Go to next', relationship: 'label' }}
            prevTooltip={{ content: 'Go to prev', relationship: 'label' }}
          >
            <CarouselNav data-part="nav">
              {(index) => <CarouselNavButton data-part={`dot${index + 1}`} aria-label={`Carousel Nav Button ${index}`} />}
            </CarouselNav>
          </CarouselNavContainer>
        </Carousel>
      </div>
    </Case>
  );
}

/** The ImageSlideshow story: thumbnails over the bottom, buttons at the sides. */
function slideshow(name) {
  // 52px of padding each side of a 424px card leaves the picture 320 wide.
  return (
    <Case key={name} name={name}>
      <div style={{ width: 424 }}>
        <Carousel data-case={name} groupSize={1} align="center" announcement={announcement}>
          <CarouselViewport data-part="viewport" style={{ marginBottom: 72 }}>
            <CarouselSlider data-part="slider">
              {[0, 1, 2].map((index) => (
                <CarouselCard
                  key={index}
                  data-part={index === 0 ? 'card1' : undefined}
                  style={{ boxSizing: 'border-box', width: '100%', paddingLeft: 52, paddingRight: 52, overflow: 'hidden' }}
                  aria-label={`${index + 1} of 3`}
                >
                  <Image src={picture} role="presentation" style={{ width: '100%' }} data-part={index === 0 ? 'picture1' : undefined} />
                </CarouselCard>
              ))}
            </CarouselSlider>
          </CarouselViewport>
          <CarouselNavContainer
            data-part="navContainer"
            layout="overlay-expanded"
            next={{ 'aria-label': 'go to next', 'data-part': 'next' }}
            prev={{ 'aria-label': 'go to prev', 'data-part': 'prev' }}
          >
            <CarouselNav data-part="nav">
              {(index) => (
                <CarouselNavImageButton
                  data-part={`dot${index + 1}`}
                  image={{ src: picture, 'data-part': `thumb${index + 1}` }}
                  aria-label={`Carousel Nav Button ${index}`}
                />
              )}
            </CarouselNav>
          </CarouselNavContainer>
        </Carousel>
      </div>
    </Case>
  );
}

/** AlignmentAndWhitespace: cards narrower than the viewport, the first selected. */
function aligned(name, align, whitespace) {
  return (
    <Case key={name} name={name}>
      <div style={{ width: CARD.width }}>
        <Carousel data-case={name} groupSize={1} align={align} whitespace={whitespace} announcement={announcement}>
          <CarouselViewport data-part="viewport">
            <CarouselSlider data-part="slider">
              {[0, 1, 2, 3, 4].map((index) => (
                <CarouselCard key={index} autoSize data-part={`card${index + 1}`} aria-label={`Card ${index + 1} of 5`}>
                  <Image src={picture} width={160} height={120} role="presentation" />
                </CarouselCard>
              ))}
            </CarouselSlider>
          </CarouselViewport>
          <CarouselNavContainer
            data-part="navContainer"
            layout="inline"
            next={{ 'aria-label': 'go to next', 'data-part': 'next' }}
            prev={{ 'aria-label': 'go to prev', 'data-part': 'prev' }}
          >
            <CarouselNav data-part="nav">
              {(index) => <CarouselNavButton data-part={`dot${index + 1}`} aria-label={`Carousel Nav Button ${index}`} />}
            </CarouselNav>
          </CarouselNavContainer>
        </Carousel>
      </div>
    </Case>
  );
}

/** One navigation dot, the case element, in a navigation of two. The first
 * dot is selected, as nothing outside a carousel moves the selection. */
function dot(name, appearance, selected, state) {
  const mine = selected ? 0 : 1;
  return (
    <Case key={name} name={name}>
      <CarouselNav totalSlides={2} appearance={appearance === 'brand' ? 'brand' : undefined}>
        {(index) => (
          <CarouselNavButton
            aria-label={`Carousel Nav Button ${index}`}
            {...(index === mine ? { 'data-case': name, ...force(state) } : {})}
          />
        )}
      </CarouselNav>
    </Case>
  );
}

/** The CarouselNav story: five dots, alone, the first selected. */
function nav(name, appearance) {
  return (
    <Case key={name} name={name}>
      <CarouselNav data-case={name} totalSlides={5} appearance={appearance === 'brand' ? 'brand' : undefined}>
        {(index) => <CarouselNavButton data-part={`dot${index + 1}`} aria-label={`Carousel Nav Button ${index}`} />}
      </CarouselNav>
    </Case>
  );
}

function imageDot(name, selected) {
  const mine = selected ? 0 : 1;
  return (
    <Case key={name} name={name}>
      <CarouselNav totalSlides={2}>
        {(index) => (
          <CarouselNavImageButton
            aria-label={`Carousel Nav Button ${index}`}
            image={{ src: picture, ...(index === mine ? { 'data-part': 'image' } : {}) }}
            {...(index === mine ? { 'data-case': name } : {})}
          />
        )}
      </CarouselNav>
    </Case>
  );
}

/** A small carousel of three cards, each the picture at its own size, whose
 * previous or next button or autoplay toggle is the case. */
function control(name, slot, props, { circular = true, activeIndex } = {}) {
  return (
    <Case key={name} name={name}>
      <div style={{ width: 320 }}>
        <Carousel groupSize={1} circular={circular} activeIndex={activeIndex} announcement={announcement}>
          <CarouselViewport>
            <CarouselSlider>
              {[0, 1, 2].map((index) => (
                <CarouselCard key={index} aria-label={`${index + 1} of 3`}>
                  <Image src={picture} role="presentation" />
                </CarouselCard>
              ))}
            </CarouselSlider>
          </CarouselViewport>
          <CarouselNavContainer layout="inline" {...{ [slot]: props }}>
            <CarouselNav>
              {(index) => <CarouselNavButton aria-label={`Carousel Nav Button ${index}`} />}
            </CarouselNav>
          </CarouselNavContainer>
        </Carousel>
      </div>
    </Case>
  );
}

function button(name, navType, state) {
  const label = navType === 'next' ? 'go to next' : 'go to prev';
  const props = { 'data-case': name, 'aria-label': label, ...(state === 'disabled' ? {} : force(state)) };
  // Disabled is Fluent's own: the first page without `circular` for the
  // previous button, the last for the next one.
  const where = state === 'disabled' ? { circular: false, activeIndex: navType === 'next' ? 2 : 0 } : {};
  return control(name, navType, props, where);
}

function autoplay(name, on, state) {
  const props = {
    'data-case': name,
    'aria-label': 'Enable autoplay',
    checked: on,
    ...force(state),
  };
  return control(name, 'autoplay', props);
}

function Render() {
  return (
    <>
      <Group title="Carousel · the Default story in each layout · circular, an autoplay toggle, six cards">
        {LAYOUTS.map((layout) => banner(`carousel/layout/${layout}`, { layout }))}
      </Group>
      <Group title="Carousel · appearance=elevated (the Appearance story)">
        {banner('carousel/appearance/elevated', { appearance: 'elevated' })}
      </Group>
      <Group title="Carousel · the ImageSlideshow story · overlay-expanded, image dots, not circular">
        {slideshow('carousel/image-slideshow')}
      </Group>
      <Group title="Carousel · align and whitespace (AlignmentAndWhitespace) · five 160px cards">
        {ALIGNS.map(([variant, align, whitespace]) => aligned(`carousel/align/${variant}`, align, whitespace))}
      </Group>
      {APPEARANCES.map((appearance) => (
        <Group key={appearance} title={`CarouselNavButton · appearance=${appearance}`}>
          {['unselected', 'selected'].flatMap((selection) =>
            DOT_STATES.map((state) => dot(`carousel/dot/${appearance}/${selection}/${state}`, appearance, selection === 'selected', state)))}
        </Group>
      ))}
      <Group title="CarouselNav · the CarouselNav story · five dots alone">
        {APPEARANCES.map((appearance) => nav(`carousel/nav/${appearance}`, appearance))}
      </Group>
      <Group title="CarouselNavImageButton">
        {['unselected', 'selected'].map((selection) => imageDot(`carousel/image-dot/${selection}`, selection === 'selected'))}
      </Group>
      {['prev', 'next'].map((navType) => (
        <Group key={navType} title={`CarouselButton · navType=${navType}`}>
          {BUTTON_STATES.map((state) => button(`carousel/button/${navType}/${state}`, navType, state))}
        </Group>
      ))}
      <Group title="CarouselAutoplayButton">
        {Object.entries(AUTOPLAY_STATES).flatMap(([toggle, states]) =>
          states.map((state) => autoplay(`carousel/autoplay/${toggle}/${state}`, toggle === 'on', state)))}
      </Group>
    </>
  );
}

const D = 'carousel/dot/neutral';
const B = 'carousel/dot/brand';

export default {
  id: 'carousel',
  component: 'Carousel',
  summary:
    'Whole carousels as the Default, Appearance, ImageSlideshow and AlignmentAndWhitespace stories compose them, with `reference/src/assets/test-picture.png` on every card, and each control alone: a navigation dot, an image dot, the previous and next buttons and the autoplay toggle. Every frame is settled on the first page.',
  parts: {
    // A slot's own `icon` prop replaces the glyph Fluent gives it, so the
    // icons are found by their place instead.
    autoplayIcon: '.fui-CarouselNavContainer__autoplay .fui-Button__icon',
    prevIcon: '.fui-CarouselNavContainer__prev .fui-Button__icon',
    nextIcon: '.fui-CarouselNavContainer__next .fui-Button__icon',
  },
  grammar: [
    ['carousel/layout/<layout>', 'The Default story: `groupSize={1}`, `circular`, six 400x300 cards each showing the picture at 1.25 (`fit="cover"`), and a `CarouselNavContainer` with an autoplay toggle, previous and next buttons and a dot per card. layout ∈ `inline`, `inline-wide`, `overlay`, `overlay-wide`, `overlay-expanded`. Parts: `viewport`, `slider`, `card1`, `picture1`, `navContainer`, `nav`, `dot1`…`dot6`, `autoplay`, `prev`, `next` and their icons `autoplayIcon`, `prevIcon`, `nextIcon` (found by selector)'],
    ['carousel/appearance/elevated', 'The Appearance story: the inline Default story with `appearance="elevated"`, in a box 64px wider so the card is still 400 wide. The same parts'],
    ['carousel/image-slideshow', 'The ImageSlideshow story: three cards with 52px of padding each side (so the picture is 320 wide at 1), the viewport 72px above the bottom, `layout="overlay-expanded"`, `align="center"`, not circular, a `CarouselNavImageButton` per card. Parts as above, `thumb1`…`thumb3` the thumbnails'],
    ['carousel/align/<variant>', 'AlignmentAndWhitespace: five `autoSize` cards each the picture at 0.5 (160x120) in a 400px carousel, `groupSize={1}`, the first selected. variant ∈ `start`, `center`, `end` (with `whitespace`), `center-contained` (`align="center"` without it). Parts `card1`…`card5` and the navigation\'s'],
    ['carousel/dot/<appearance>/<selection>/<state>', 'One `CarouselNavButton` (the case element) in a `CarouselNav` of two. appearance ∈ `neutral` (the default), `brand`; selection ∈ `unselected`, `selected`; state ∈ `rest`, `hover`, `pressed`, `focus`. The dot itself is the button\'s `::after`, recorded as the case\'s `after`'],
    ['carousel/nav/<appearance>', 'The CarouselNav story: a `CarouselNav` (the case element) of five dots, the first selected, outside any carousel. Parts `dot1`…`dot5`'],
    ['carousel/image-dot/<selection>', 'One `CarouselNavImageButton` (the case element) showing the picture, in a navigation of two. Part `image`'],
    ['carousel/button/<navType>/<state>', 'One `CarouselButton` (the case element) in a carousel of three cards, each the picture at its own size. navType ∈ `prev`, `next`; state ∈ `rest`, `hover`, `pressed`, `focus`, `disabled`. Disabled is Fluent\'s own: not circular, on the first page for `prev` and the last for `next`. Part `prevIcon` or `nextIcon`'],
    ['carousel/autoplay/<toggle>/<state>', 'One `CarouselAutoplayButton` (the case element) in the same small carousel. toggle ∈ `off`, `on` (`checked`); state ∈ `rest`, `hover`, `pressed`, `focus` off, `rest`, `hover` on. Part `autoplayIcon`'],
  ],
  states: 'Hover and press are forced on the control itself (`:hover`, `:hover:active`); keyboard focus is tabster\'s `data-fui-focus-visible` on it. Selection, `checked` and disabled are Fluent\'s own state.',
  fidelity: [
    { rest: 'carousel/dot/neutral/selected/rest', hover: 'carousel/dot/neutral/selected/hover', pressed: 'carousel/dot/neutral/selected/pressed', focus: 'carousel/dot/neutral/selected/focus' },
    { rest: 'carousel/button/next/rest', hover: 'carousel/button/next/hover', pressed: 'carousel/button/next/pressed', focus: 'carousel/button/next/focus' },
    { rest: 'carousel/autoplay/off/rest', hover: 'carousel/autoplay/off/hover', pressed: 'carousel/autoplay/off/pressed', focus: 'carousel/autoplay/off/focus' },
  ],
  notes: [
    `**A dot is the button's \`::after\`, in a button of {{${D}/unselected/rest#box.width}}x{{${D}/unselected/rest#box.height}}.** The dot is {{${D}/unselected/rest#after.width|px}}x{{${D}/unselected/rest#after.height|px}}, round, with {{${D}/unselected/rest#style.paddingTop}} of padding all round. A selected dot is a pill {{${D}/selected/rest#after.width|px}}x{{${D}/selected/rest#after.height|px}} with radius {{${D}/selected/rest#after.borderTopLeftRadius}}, and its button's side padding shrinks to {{${D}/selected/rest#style.paddingLeft}}, so the button stays {{${D}/selected/rest#box.width}} wide and nothing moves.`,
    `**A neutral dot is one colour at four opacities.** \`{{${D}/unselected/rest#after.backgroundColor}}\` (colorNeutralForeground1): unselected at {{${D}/unselected/rest#after.opacity}}, {{${D}/unselected/hover#after.opacity}} hovered and {{${D}/unselected/pressed#after.opacity}} pressed; selected at {{${D}/selected/rest#after.opacity}}, {{${D}/selected/hover#after.opacity}} hovered and {{${D}/selected/pressed#after.opacity}} pressed, so a press makes a selected dot lighter and an unselected one darker.`,
    `**Brand colours the selected dot and the pointer.** Selected \`{{${B}/selected/rest#after.backgroundColor}}\`, hovered \`{{${B}/selected/hover#after.backgroundColor}}\`, pressed \`{{${B}/selected/pressed#after.backgroundColor}}\`, all at {{${B}/selected/hover#after.opacity}}. An unselected brand dot is neutral at rest (\`{{${B}/unselected/rest#after.backgroundColor}}\` at {{${B}/unselected/rest#after.opacity}}) but takes the brand's hover and pressed colours under the pointer, at the neutral opacities: \`{{${B}/unselected/hover#after.backgroundColor}}\` at {{${B}/unselected/hover#after.opacity}}, \`{{${B}/unselected/pressed#after.backgroundColor}}\` at {{${B}/unselected/pressed#after.opacity}}. In high contrast the neutral dot is \`{{high-contrast:${D}/unselected/rest#after.backgroundColor}}\` and the brand one \`{{high-contrast:${B}/selected/rest#after.backgroundColor}}\`.`,
    `**Focus is a border inside a box that grows.** A focused dot gets a {{${D}/unselected/focus#style.borderTopWidth}} \`{{${D}/unselected/focus#style.borderTopColor}}\` border with radius {{${D}/unselected/focus#style.borderTopLeftRadius}} and a margin of {{${D}/unselected/focus#style.marginTop}} that takes it back out of the layout: the box is {{${D}/unselected/focus#box.width}}x{{${D}/unselected/focus#box.height}} and the dot does not move.`,
    `**The dots sit on a pill.** \`CarouselNav\` is a row on \`{{carousel/nav/neutral#style.backgroundColor}}\` (colorNeutralBackgroundAlpha; \`{{dark:carousel/nav/neutral#style.backgroundColor}}\` in dark) with radius {{carousel/nav/neutral#style.borderTopLeftRadius}} and side margins of {{carousel/nav/neutral#style.marginLeft}}, {{carousel/nav/neutral#box.width}}x{{carousel/nav/neutral#box.height}} for five dots. In a container its vertical margin is \`auto\`, which centres it on the 32px buttons: the nav is at y={{carousel/layout/inline#parts.nav.box.y}} under buttons at y={{carousel/layout/inline#parts.prev.box.y}}.`,
    `**The container is a centred row: autoplay, previous, the dots, next.** Inline it is {{carousel/layout/inline#parts.navContainer.style.marginTop}} below the viewport, and the row is centred: in a 400px carousel the autoplay toggle is at x={{carousel/layout/inline#parts.autoplay.box.x}}. \`inline-wide\` pushes the previous button left of the dots and next to the far right with auto margins (previous at x={{carousel/layout/inline-wide#parts.prev.box.x}}, next's icon at x={{carousel/layout/inline-wide#parts.nextIcon.box.x}}); the dots stay centred.`,
    `**Overlays are over the card.** \`overlay\` is the same row placed {{carousel/layout/overlay#parts.navContainer.style.bottom}} from the bottom of the carousel (y={{carousel/layout/overlay#parts.navContainer.box.y}}). \`overlay-wide\` adds {{carousel/layout/overlay-wide#parts.autoplay.style.marginLeft}} at the start of the autoplay toggle (or of the previous button when there is no toggle) and at the end of next. \`overlay-expanded\` fills the carousel: previous and next are vertically centred {{carousel/layout/overlay-expanded#parts.prev.box.x}}px in from each side (y={{carousel/layout/overlay-expanded#parts.prev.box.y}}), the dots are {{carousel/layout/overlay-expanded#parts.nav.box.y}}px down, 16px above the bottom, and the autoplay toggle is at x={{carousel/layout/overlay-expanded#parts.autoplay.box.x}}, y={{carousel/layout/overlay-expanded#parts.autoplay.box.y}}.`,
    `**Previous and next are subtle icon buttons.** {{carousel/button/next/rest#box.width}}x{{carousel/button/next/rest#box.height}}, the 20px chevrons in \`{{carousel/button/next/rest#parts.nextIcon.style.color}}\`; hovered \`{{carousel/button/next/hover#style.backgroundColor}}\` with the chevron \`{{carousel/button/next/hover#parts.nextIcon.style.color}}\`, pressed \`{{carousel/button/next/pressed#style.backgroundColor}}\` and \`{{carousel/button/next/pressed#parts.nextIcon.style.color}}\`. Fluent writes \`colorNeutralBackgroundAlpha\` for them too, but the button's own subtle background wins. Disabled is \`{{carousel/button/prev/disabled#parts.prevIcon.style.color}}\`: the previous button on the first page and next on the last, unless the carousel is circular.`,
    `**The autoplay toggle is a secondary toggle button with no border at rest.** Off it is \`{{carousel/autoplay/off/rest#style.backgroundColor}}\` with a transparent border and PlayCircle in \`{{carousel/autoplay/off/rest#parts.autoplayIcon.style.color}}\`; hovered \`{{carousel/autoplay/off/hover#style.backgroundColor}}\` with a \`{{carousel/autoplay/off/hover#style.borderTopColor}}\` border, pressed \`{{carousel/autoplay/off/pressed#style.backgroundColor}}\` / \`{{carousel/autoplay/off/pressed#style.borderTopColor}}\`. On (checked) it shows PauseCircle on \`{{carousel/autoplay/on/rest#style.backgroundColor}}\` with a \`{{carousel/autoplay/on/rest#style.borderTopColor}}\` border. Focus on either kind of button is the button's own: a \`{{carousel/button/next/focus#style.borderTopColor}}\` border and \`{{carousel/button/next/focus#style.boxShadow}}\`.`,
    `**Elevated rounds and lifts each card.** The root gets a margin and a padding of {{carousel/appearance/elevated#style.paddingTop}}, each card radius {{carousel/appearance/elevated#parts.card1.style.borderTopLeftRadius}}, \`overflow: hidden\` and \`box-shadow: {{carousel/appearance/elevated#parts.card1.style.boxShadow}}\`, and the slider a gap of {{carousel/appearance/elevated#parts.slider.style.columnGap}}. The root clips what is outside its padding box (\`overflow-x: hidden\` makes \`overflow-y\` auto), so the shadow is cut at the padding.`,
    `**A card is the viewport's width; an \`autoSize\` card is its content's.** The Default story's cards are {{carousel/layout/inline#parts.card1.box.width}}x{{carousel/layout/inline#parts.card1.box.height}}. A card that holds an \`<img>\` and no height is as tall as the picture's line: in the ImageSlideshow story the 240px picture makes a {{carousel/image-slideshow#parts.card1.box.height}}px card.`,
    `**A page is placed by \`align\`.** The first of five 160px cards in a 400px carousel is at x={{carousel/align/start#parts.card1.box.x}} with \`align="start"\`, {{carousel/align/center#parts.card1.box.x}} with \`center\` and {{carousel/align/end#parts.card1.box.x}} with \`end\` when \`whitespace\` lets the slider leave room before it. Without \`whitespace\` (the default) the positions are clamped to the slider's extent, so \`center\` puts the first card at x={{carousel/align/center-contained#parts.card1.box.x}}.`,
    `**An image dot is the picture in the browser's own button.** {{carousel/image-dot/unselected#parts.image.box.width}}x{{carousel/image-dot/unselected#parts.image.box.height}}, {{carousel/image-dot/selected#parts.image.box.width}}x{{carousel/image-dot/selected#parts.image.box.height}} selected, with radius {{carousel/image-dot/unselected#parts.image.style.borderTopLeftRadius}} and side margins of {{carousel/image-dot/unselected#style.marginLeft}}. Fluent sets no border width, so the button keeps Chromium's {{carousel/image-dot/unselected#style.borderTopWidth}} border, transparent, through which Chromium's own button face (\`{{carousel/image-dot/unselected#style.backgroundColor}}\`) shows round the picture. That colour is the browser's, not Fluent's.`,
  ],
  Render,
};
