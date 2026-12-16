import * as React from 'react';
import {
  OverlayDrawer, InlineDrawer, DrawerHeader, DrawerHeaderTitle, DrawerHeaderNavigation, DrawerBody, DrawerFooter, Button,
  Toolbar, ToolbarGroup, ToolbarButton,
} from '@fluentui/react-components';
// The 24px drawings, as every Drawer story passes them: the Button's icon
// slot is 20px, so each is scaled into it.
import { Dismiss24Regular, ArrowLeft24Regular, ArrowClockwise24Regular, Settings24Regular } from '@fluentui/react-icons';
import { CoreCase as Case, Group } from '../shell.jsx';
import { STATES, forceFor } from '../force.js';

const SIZES = ['small', 'medium', 'large', 'full'];
const BOTTOM_STAGE = { small: 345, medium: 615, large: 900, full: 420 };

// The header, composed as Fluent's stories compose it. Every story but two
// (Default, Size, Position, Separator, Overlay) gives the title a Close
// button as its action and has no navigation row. The two with a navigation
// row (WithNavigation, MultipleLevels) put a Back button and a Toolbar in
// it, Close being the toolbar's last button, and give the title no action:
// no story has both a navigation row and a title action.
function Header({ navigation, state }) {
  const closeProps = { disabled: state === 'disabled', ...forceFor('self', state).root };
  if (!navigation) {
    return (
      <DrawerHeader>
        <DrawerHeaderTitle action={<Button data-part="close" appearance="subtle" icon={<Dismiss24Regular />}
          aria-label="Close" {...closeProps} />}>Report settings</DrawerHeaderTitle>
      </DrawerHeader>
    );
  }
  return (
    <DrawerHeader>
      {/* The story's own class: `display: flex; justify-content: space-between`. */}
      <DrawerHeaderNavigation style={{ display: 'flex', justifyContent: 'space-between' }}>
        <Button data-part="back" appearance="subtle" icon={<ArrowLeft24Regular />} aria-label="Back" />
        <Toolbar data-part="toolbar">
          <ToolbarGroup>
            <ToolbarButton data-part="reload" aria-label="Reload content" appearance="subtle" icon={<ArrowClockwise24Regular />} />
            <ToolbarButton data-part="settings" aria-label="Settings" appearance="subtle" icon={<Settings24Regular />} />
            <ToolbarButton data-part="close" aria-label="Close panel" appearance="subtle" icon={<Dismiss24Regular />} {...closeProps} />
          </ToolbarGroup>
        </Toolbar>
      </DrawerHeaderNavigation>
      <DrawerHeaderTitle>Report settings</DrawerHeaderTitle>
    </DrawerHeader>
  );
}

function DrawerCase({ name, type, position, size, modalType, separator, state, navigation, open = true }) {
  const [stage, setStage] = React.useState(null);
  const Drawer = type === 'overlay' ? OverlayDrawer : InlineDrawer;
  const modalProps = type === 'overlay'
    ? { mountNode: stage, modalType, backdrop: { 'data-part': 'backdrop', 'data-part-of': name } }
    : { separator };
  return (
    <Case name={name} bodyStyle={open ? { paddingBlock: 20 } : undefined}>
      <div ref={setStage} style={{ position: 'relative', display: 'flex', alignItems: position === 'bottom' ? 'flex-end' : 'stretch',
        justifyContent: position === 'end' ? 'flex-end' : 'flex-start', width: '100vw',
        height: open && position === 'bottom' ? BOTTOM_STAGE[size] : open ? 260 : undefined }}>
        {!open && <Button data-case={name}>Open settings</Button>}
        {stage && (
          <Drawer data-case={open ? name : undefined} data-case-pad="20" open={open} position={position} size={size} aria-label="Report settings" {...modalProps}>
            <Header navigation={navigation} state={state} />
            <DrawerBody>Choose which changes to include in the report.</DrawerBody>
            <DrawerFooter><Button data-part="save" appearance="primary">Save</Button><Button>Cancel</Button></DrawerFooter>
          </Drawer>
        )}
      </div>
    </Case>
  );
}

function Render() {
  return ['overlay', 'inline'].map((type) => (
    <Group key={type} title={`Drawer · ${type}`} column>
      {(type === 'overlay' ? ['modal', 'non-modal', 'alert'] : ['plain', 'separator']).flatMap((variant) =>
        ['start', 'end', 'bottom'].flatMap((position) =>
          (variant === 'modal' || variant === 'plain' ? SIZES : ['small']).map((size) => {
            const name = `drawer/${type}/${variant}/${position}/${size}/open`;
            return <DrawerCase key={name} {...{ name, type, position, size }} modalType={variant} separator={variant === 'separator'} />;
          }),
        ),
      )}
      {STATES.map((state) => {
        const name = `drawer/${type}/close-button/${state}`;
        return <DrawerCase key={name} {...{ name, type, state }} position="start" size="small" modalType="non-modal" />;
      })}
      {STATES.map((state) => {
        const name = `drawer/${type}/navigation/${state}`;
        return <DrawerCase key={name} {...{ name, type, state }} navigation position="start" size="small" modalType="non-modal" />;
      })}
      <DrawerCase name={`drawer/${type}/closed/rest`} type={type} position="start" size="small" modalType="non-modal" open={false} />
    </Group>
  ));
}

export default {
  id: 'drawer',
  component: 'Drawer',
  bare: true,
  parts: {
    header: '.fui-DrawerHeader', navigation: '.fui-DrawerHeaderNavigation', title: '.fui-DrawerHeaderTitle',
    heading: '.fui-DrawerHeaderTitle__heading', body: '.fui-DrawerBody', footer: '.fui-DrawerFooter',
  },
  grammar: [
    ['drawer/<form>/<modality-or-separator>/<position>/<size>/open',
      'Overlay is modal, non-modal or alert. Inline has a plain or separator edge. All sizes and positions are captured for modal and plain, with the small size used for the other variants. Side drawers use a 260px-tall application region. Bottom drawers use a taller region sized for each drawer.'],
    ['drawer/<form>/close-button/<state>', "Small start drawer with the state on the Close button, which is the title's action."],
    ['drawer/<form>/navigation/<state>', "Small start drawer with a navigation row as Fluent's WithNavigation story composes it: a Back button, and a Toolbar of Reload, Settings and Close. The title has no action. The state is on the toolbar's Close button."],
    ['drawer/<form>/closed/rest', 'The application button with the drawer unmounted through open=false.'],
  ],
  states: 'Open mounts the real drawer with the requested modality; closed drawers are unmounted. OverlayDrawer uses its mountNode prop to place the surface and backdrop in the application region.',
  notes: [
    "**The header is composed as Fluent's stories compose it.** Open, close-button and closed cases give the title a Close action and have no navigation row, as the Default, Size, Position, Separator and Overlay stories do. Navigation cases have the row and no title action, as WithNavigation and MultipleLevels do: the row is {{drawer/overlay/navigation/rest#parts.navigation.box.height}}px tall, the height of its toolbar, where a title with an action is {{drawer/overlay/close-button/rest#parts.title.box.height}}px.",
    "**The modal backdrop belongs to the surrounding region.** For the small start drawer the backdrop spans {{drawer/overlay/modal/start/small/open#parts.backdrop.box.width}}px while the surface is {{drawer/overlay/modal/start/small/open#box.width}}px wide. Its fill is `{{drawer/overlay/modal/start/small/open#parts.backdrop.style.backgroundColor}}`. Non-modal has no backdrop part.",
    "**Bottom maps size to height.** The small modal bottom drawer is {{drawer/overlay/modal/bottom/small/open#box.width}} × {{drawer/overlay/modal/bottom/small/open#box.height}}. The small modal start drawer uses that same size for its width.",
    "**The inner layout pays for the outer edge.** The small overlay header is {{drawer/overlay/modal/start/small/open#parts.header.box.width}}px wide inside its surface. Header and body share {{drawer/overlay/modal/start/small/open#parts.header.style.paddingLeft}} and {{drawer/overlay/modal/start/small/open#parts.body.style.paddingLeft}} left padding. The footer gap is {{drawer/overlay/modal/start/small/open#parts.footer.style.columnGap}}.",
    "**High Contrast exception in gpui-fluent.** Fluent UI React measures a top border of `{{high-contrast:drawer/overlay/non-modal/bottom/small/open#style.borderTopWidth}}` on the non-modal bottom overlay, as on the modal and alert variants. Its black `shadow64` disappears against a black page. When `colorTransparentStroke` is visible (High Contrast in the supplied themes), gpui-fluent draws a 1px top border in that colour. As with the side borders, it takes space inside the surface. Content starts 1px lower and the outer height stays fixed. Light and Dark keep the measured geometry. Inline bottom drawers still require a separator.",
  ],
  Render,
};
