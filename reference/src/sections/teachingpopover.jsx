import * as React from 'react';
import {
  Button,
  Image,
  TeachingPopover,
  TeachingPopoverBody,
  TeachingPopoverCarousel,
  TeachingPopoverCarouselCard,
  TeachingPopoverCarouselFooter,
  TeachingPopoverCarouselNav,
  TeachingPopoverCarouselNavButton,
  TeachingPopoverCarouselPageCount,
  TeachingPopoverFooter,
  TeachingPopoverHeader,
  TeachingPopoverSurface,
  TeachingPopoverTitle,
  TeachingPopoverTrigger,
} from '@fluentui/react-components';
import picture from '../assets/test-picture.png';
import { Group, Stage } from '../shell.jsx';
import { forceFor } from '../force.js';

/* TeachingPopover, captured open.
 *
 * Composed as Fluent's stories compose it. Default and AppearanceBrand: a
 * `TeachingPopoverHeader` (its default lightbulb and dismiss button), a
 * `TeachingPopoverBody` whose `media` is an `Image fit="cover"`, holding a
 * `TeachingPopoverTitle` and a line of text, and a `TeachingPopoverFooter`
 * with `primary` and `secondary`. Carousel and CarouselBrand: the header,
 * then a `TeachingPopoverCarousel` of three cards, each a body like the one
 * above, and a `TeachingPopoverCarouselFooter` with `next`, `previous`,
 * `initialStepText` and `finalStepText` around a `TeachingPopoverCarouselNav`
 * of dots. CarouselText: the same with a `TeachingPopoverCarouselPageCount`
 * in place of the dots. The stories' trigger is a default `Button`; here it
 * is part `trigger`, outside the case.
 *
 * What the stories leave at a default is varied once each: the media's
 * `mediaLength`, no media, the footer's `footerLayout="vertical"`, a footer
 * with `primary` only, the carousel on each of its pages, and the carousel
 * footer's `layout="offset"`. A state of a button inside the surface is
 * forced on that button. */

const APPEARANCES = ['default', 'brand'];

const TRIGGER = 'TeachingPopover trigger';
const HEADER = 'Tips';
const PAGES = [
  ['Move tasks', 'Drag a task to another day to move it.'],
  ['Pin tasks', 'Pin a task to keep it at the top.'],
  ['Share plans', 'Send a plan to everyone on the team.'],
];

/** The content of a case: its body, its footer, and the height of the stage
 * it needs, which leaves 24px of canvas round the surface and its trigger. */
const CONTENTS = {
  'media-short': { media: 'short', height: 380 },
  'media-medium': { media: 'medium', height: 440 },
  'media-tall': { media: 'tall', height: 560 },
  text: { height: 250 },
  'footer-vertical': { media: 'short', footerLayout: 'vertical', height: 420 },
  'primary-only': { media: 'short', secondary: false, height: 380 },
  'carousel-first': { carousel: 'nav', page: 0, height: 380 },
  'carousel-middle': { carousel: 'nav', page: 1, height: 380 },
  'carousel-last': { carousel: 'nav', page: 2, height: 380 },
  'carousel-count-middle': { carousel: 'count', page: 1, height: 380 },
  'carousel-offset-middle': { carousel: 'nav', layout: 'offset', page: 1, height: 380 },
};

/** The states each content is captured in. `rest` is every one's. */
const STATES = {
  'media-short': ['rest', 'primary-hover', 'primary-pressed', 'secondary-hover', 'dismiss-focus'],
  'carousel-middle': ['rest', 'next-hover', 'previous-hover', 'dot-focus'],
};

/** The forced attributes of the part a state names, or none. */
function forced(state, part) {
  if (state === 'rest' || !state.startsWith(`${part}-`)) return {};
  const { 'data-case-pad': _pad, ...attrs } = forceFor('self', state.slice(part.length + 1)).root;
  return attrs;
}

function Media() {
  return <Image alt="A test picture" fit="cover" src={picture} />;
}

/** A body: the media, if any, a title and a line of text. */
function Body({ index, media }) {
  const [title, text] = PAGES[index];
  return (
    <TeachingPopoverBody
      media={media ? <Media /> : undefined}
      mediaLength={media && media !== 'short' ? media : undefined}
    >
      <TeachingPopoverTitle>{title}</TeachingPopoverTitle>
      <div data-part="text">{text}</div>
    </TeachingPopoverBody>
  );
}

function Header({ state }) {
  return (
    <TeachingPopoverHeader dismissButton={forced(state, 'dismiss')}>{HEADER}</TeachingPopoverHeader>
  );
}

function Carousel({ content, state }) {
  const nav = content.carousel === 'nav';
  return (
    <TeachingPopoverCarousel defaultValue={String(content.page + 1)}>
      {PAGES.map((_, index) => (
        <TeachingPopoverCarouselCard key={index} value={String(index + 1)}>
          <Body index={index} media="short" />
        </TeachingPopoverCarouselCard>
      ))}
      <TeachingPopoverCarouselFooter
        layout={content.layout}
        next={{ children: 'Next', ...forced(state, 'next') }}
        previous={{ children: 'Previous', ...forced(state, 'previous') }}
        initialStepText="Close"
        finalStepText="Finish"
      >
        {nav ? (
          <TeachingPopoverCarouselNav>
            {(value) => (
              <TeachingPopoverCarouselNavButton
                aria-label={`Tip ${value}`}
                data-part={`dot${value}`}
                {...(Number(value) === content.page + 1 ? forced(state, 'dot') : {})}
              />
            )}
          </TeachingPopoverCarouselNav>
        ) : (
          <TeachingPopoverCarouselPageCount>
            {(current, total) => `${current} of ${total}`}
          </TeachingPopoverCarouselPageCount>
        )}
      </TeachingPopoverCarouselFooter>
    </TeachingPopoverCarousel>
  );
}

function Case({ name, appearance, content, state }) {
  return (
    <Stage name={name} width={420} height={content.height} padding={24} align="flex-end" justify="center">
      <TeachingPopover open appearance={appearance === 'default' ? undefined : appearance}>
        <TeachingPopoverTrigger>
          <Button data-part-of={name} data-part="trigger">{TRIGGER}</Button>
        </TeachingPopoverTrigger>
        <TeachingPopoverSurface data-case={name} data-case-pad="24">
          <Header state={state} />
          {content.carousel ? (
            <Carousel content={content} state={state} />
          ) : (
            <>
              <Body index={0} media={content.media} />
              <TeachingPopoverFooter
                footerLayout={content.footerLayout}
                primary={{ children: 'Learn more', ...forced(state, 'primary') }}
                secondary={content.secondary === false ? undefined : { children: 'Got it', ...forced(state, 'secondary') }}
              />
            </>
          )}
        </TeachingPopoverSurface>
      </TeachingPopover>
    </Stage>
  );
}

function Render() {
  return APPEARANCES.map((appearance) => (
    <Group key={appearance} title={`TeachingPopover · appearance=${appearance}`}>
      {Object.entries(CONTENTS).flatMap(([key, content]) =>
        (STATES[key] || ['rest']).map((state) => {
          const name = `teachingpopover/${appearance}/${key}/${state}`;
          return <Case key={name} name={name} appearance={appearance} content={content} state={state} />;
        }),
      )}
    </Group>
  ));
}

const s = 'teachingpopover/default/media-short/rest';
const b = 'teachingpopover/brand/media-short/rest';
const c = 'teachingpopover/default/carousel-middle/rest';
const t = 'teachingpopover/default/text/rest';
export default {
  id: 'teachingpopover',
  component: 'TeachingPopover',
  fitViewport: true,
  Render,
  summary: 'Each popover is open above a default `Button` labelled `TeachingPopover trigger` (part `trigger`, outside the case). The case element is the `TeachingPopoverSurface`; its PNG is the union of the surface and its trigger, padded by 24px for the shadow. Every media is the shared 320x240 test picture as an `Image fit="cover"`.',
  parts: {
    // The surface's first child is a focus sentinel; the arrow is its first div.
    arrow: ':scope > div:first-of-type',
    header: '.fui-TeachingPopoverHeader',
    icon: '.fui-TeachingPopoverHeader__icon',
    iconSvg: '.fui-TeachingPopoverHeader__icon > svg',
    dismiss: '.fui-TeachingPopoverHeader__dismissButton',
    dismissSvg: '.fui-TeachingPopoverHeader__dismissButton > svg',
    body: '.fui-TeachingPopoverBody',
    media: '.fui-TeachingPopoverBody__media',
    picture: '.fui-TeachingPopoverBody__media > img',
    title: '.fui-TeachingPopoverTitle',
    footer: '.fui-TeachingPopoverFooter',
    primary: '.fui-TeachingPopoverFooter__primary',
    secondary: '.fui-TeachingPopoverFooter__secondary',
    carouselFooter: '.fui-TeachingPopoverCarouselFooter',
    previous: '.fui-TeachingPopoverCarouselFooter__previous',
    next: '.fui-TeachingPopoverCarouselFooter__next',
    nav: '.fui-TeachingPopoverCarouselNav',
    pageCount: '.fui-TeachingPopoverCarouselPageCount',
  },
  grammar: [
    ['teachingpopover/<appearance>/<content>/<state>', 'appearance ∈ `default` (no `appearance` prop), `brand`. content ∈ `media-short`, `media-medium`, `media-tall` (a body with media at that `mediaLength`, and a footer of `primary` and `secondary`), `text` (no media), `footer-vertical` (`footerLayout="vertical"`), `primary-only` (no `secondary`), `carousel-first`, `carousel-middle`, `carousel-last` (the carousel with dots, on page 1, 2 or 3 of 3), `carousel-count-middle` (a page count in place of the dots), `carousel-offset-middle` (the carousel footer\'s `layout="offset"`). state ∈ `rest`; for `media-short` also `primary-hover`, `primary-pressed`, `secondary-hover`, `dismiss-focus`; for `carousel-middle` also `next-hover`, `previous-hover`, `dot-focus` (the selected dot). The state is forced on the button it names. The case element is the `TeachingPopoverSurface`; part `trigger` is the button it opens from, with `box.x` / `box.y` giving its offset from the surface\'s top-left corner; part `text` is the line of text under the title, and `dot1` to `dot3` the carousel\'s dots'],
  ],
  states: 'Every popover is open, by its real `open` prop. A hover, a press or a focus is forced on the one button inside the surface the state names (Button\'s own `:hover`, `:hover:active`, and `data-fui-focus-visible` for the dismiss button and a dot).',
  notes: [
    `**The surface touches its trigger, and its arrow lies over the trigger.** \`withArrow\` defaults to true, but TeachingPopover turns it on after Popover has placed the surface, which is therefore placed as one without an arrow is: the trigger's top is at y={{${s}#parts.trigger.box.y}} under a {{${s}#box.height}}px surface. The arrow is still drawn, {{${s}#parts.arrow.box.width}}x{{${s}#parts.arrow.box.height}} at y={{${s}#parts.arrow.box.y}}, so its lower half covers the top of the trigger.`,
    `**The surface is at least {{${t}#style.minWidth}} wide**, padded {{${s}#style.paddingTop}} inside a {{${s}#style.borderTopWidth}} border, with corners of {{${s}#style.borderTopLeftRadius}}: {{${t}#box.width}}px wide without media. **Media makes it {{${s}#box.width}}px**: the media box's aspect ratio gives it a width of its own, 288px (Fluent's \`popoverBodyDimension\`) whatever the picture is, and the surface wraps it.`,
    `**The media's height is its aspect ratio**: short is 288:117, medium 288:176, tall 1:1, so the {{${s}#parts.media.box.width}}px-wide box is {{${s}#parts.media.box.height}}px tall at short, {{teachingpopover/default/media-medium/rest#parts.media.box.height}}px at medium and {{teachingpopover/default/media-tall/rest#parts.media.box.height}}px at tall, with {{${s}#parts.media.style.marginBottom}} under it. The picture covers it.`,
    `**The header is caption text**: {{${s}#parts.header.style.fontSize}}/{{${s}#parts.header.style.lineHeight}} semibold in \`{{${s}#parts.header.style.color}}\`, {{${s}#parts.header.style.paddingBottom}} under it, and {{${s}#parts.header.box.height}}px tall because the dismiss button is: {{${s}#parts.dismiss.box.width}}x{{${s}#parts.dismiss.box.height}}, a {{${s}#parts.dismissSvg.box.width}}px glyph in \`{{${s}#parts.dismiss.style.color}}\` inside {{${s}#parts.dismiss.style.paddingTop}} of padding and a border on every side but the right. The lightbulb is the 16px drawing at {{${s}#parts.icon.box.width}}x{{${s}#parts.icon.box.height}} in \`{{${s}#parts.icon.style.color}}\`, {{${s}#parts.icon.style.marginRight}} before the text.`,
    `**The title** is {{${s}#parts.title.style.fontSize}}/{{${s}#parts.title.style.lineHeight}} semibold, {{${s}#parts.title.style.paddingBottom}} above the text. The body has {{${s}#parts.body.style.paddingBottom}} under it and the footer {{${s}#parts.footer.style.paddingTop}} over it, so {{${s}#parts.footer.style.paddingTop}} + {{${s}#parts.body.style.paddingBottom}} separate the text from the buttons. A carousel's footer has no padding of its own.`,
    `**Footer buttons are at least {{${s}#parts.primary.style.minWidth}} wide** and end-aligned, primary first, {{${s}#parts.footer.style.columnGap}} apart. Vertical stacks them at full width. On brand the primary is \`{{${b}#parts.primary.style.backgroundColor}}\` with \`{{${b}#parts.primary.style.color}}\` text and the secondary is a primary button with a \`{{${b}#parts.secondary.style.borderTopColor}}\` border.`,
    `**The dots** are {{${c}#parts.dot1.box.width}}x{{${c}#parts.dot1.box.height}} circles at 30% of the brand colour (\`{{${c}#parts.dot1.style.backgroundColor}}\`), the selected one {{${c}#parts.dot2.box.width}}px wide with {{${c}#parts.dot2.style.borderTopLeftRadius}} corners in \`{{${c}#parts.dot2.style.backgroundColor}}\`, {{${c}#parts.nav.style.columnGap}} apart. On the first page the back button reads \`Close\`, on the last the next button reads \`Finish\`.`,
  ],
};
