import * as React from 'react';
import { Skeleton, SkeletonItem } from '@fluentui/react-components';
import { CoreCase as Case, Group } from '../shell.jsx';

const SIZES = [8, 12, 14, 16, 20, 22, 24, 28, 32, 36, 40, 48, 52, 56, 64, 72, 92, 96, 120, 128];

function Render() {
  return ['opaque', 'translucent'].flatMap((appearance) => ['wave', 'pulse'].map((animation) => (
    <Group key={`${appearance}-${animation}`} title={`Skeleton · ${appearance} · ${animation}`}>
      {['circle', 'square', 'rectangle'].flatMap((shape) => SIZES.map((size) => {
        const name = `skeleton/${appearance}/${animation}/${shape}/${size}`;
        return (
          <Case key={name} name={name} bodyStyle={{ width: 152 }}>
            <Skeleton animation={animation} appearance={appearance} aria-label="Loading">
              <SkeletonItem data-case={name} shape={shape} size={size} />
            </Skeleton>
          </Case>
        );
      }))}
      <Case name={`skeleton/${appearance}/${animation}/profile`} bodyStyle={{ width: 240 }}>
        <Skeleton data-case={`skeleton/${appearance}/${animation}/profile`} animation={animation}
          appearance={appearance} aria-label="Loading profile">
          <div style={{ display: 'flex', gap: 12, alignItems: 'center' }}>
            <SkeletonItem data-part="avatar" shape="circle" size={48} />
            <div style={{ display: 'grid', gap: 8, flexGrow: 1 }}>
              <SkeletonItem data-part="title" size={16} />
              <SkeletonItem data-part="description" size={12} />
            </div>
          </div>
        </Skeleton>
      </Case>
    </Group>
  )));
}

export default {
  id: 'skeleton',
  component: 'Skeleton',
  freeze: { atMs: 500, why: 'Sample the wave and pulse at the same elapsed time in each theme and crop.' },
  parts: { overlay: '.fui-SkeletonItem::after' },
  grammar: [
    ['skeleton/<appearance>/<animation>/<shape>/<size>', 'A SkeletonItem inside a 152px-wide Skeleton. Appearance is opaque or translucent, animation is wave or pulse, and shape is circle, square or rectangle. Size is Fluent’s numeric size prop.'],
    ['skeleton/<appearance>/<animation>/profile', 'An avatar placeholder beside two text placeholders, in a 240px-wide Skeleton.'],
  ],
  states: 'Loading placeholders are passive. The animation is paused through the existing capture freeze mechanism.',
  notes: [
    "**Rectangle inherits available width.** At the same size prop the circle is {{skeleton/opaque/wave/circle/48#box.width}}px wide and the rectangle is {{skeleton/opaque/wave/rectangle/48#box.width}}px wide. Their heights are {{skeleton/opaque/wave/circle/48#box.height}}px and {{skeleton/opaque/wave/rectangle/48#box.height}}px.",
    "**Both effects paint in ::after.** The wave has `{{skeleton/opaque/wave/rectangle/48#after.backgroundImage}}`. The pulse at the captured instant has opacity {{skeleton/opaque/pulse/rectangle/48#after.opacity}} and fill `{{skeleton/opaque/pulse/rectangle/48#after.backgroundColor}}`.",
    "**Translucent uses a different gradient.** The translucent wave has `{{skeleton/translucent/wave/rectangle/48#after.backgroundImage}}`, clipped by the root’s `{{skeleton/translucent/wave/rectangle/48#style.overflowX}}` overflow.",
  ],
  Render,
};
