import { mount } from '@vue/test-utils'
import { describe, expect, it } from 'vitest'
import { defineComponent, h } from 'vue'
import FolderCard from '../../app/components/FolderCard.vue'

const NuxtLink = defineComponent({
  props: { to: String },
  setup: (props, { slots }) => () => h('a', { href: props.to }, slots.default?.()),
})
const passthrough = defineComponent({ setup: (_, { slots }) => () => h('div', slots.default?.()) })

function render(props: Record<string, unknown>) {
  return mount(FolderCard, {
    props: { title: 'Doc', ...props },
    global: { components: { NuxtLink, ContextMenu: passthrough, MacOSFolderIcon: passthrough } },
  })
}

describe('FolderCard', () => {
  it.each([{}, { tag: 'Công khai' }])('never dumps the component definition when `to` is set (%o)', (extra) => {
    const w = render({ to: '/documents/1/edit', ...extra })
    expect(w.find('a').attributes('href')).toBe('/documents/1/edit')
    expect(w.text()).not.toMatch(/NuxtLink|__name|\{/)
    expect(w.text()).toBe(`Doc${'tag' in extra ? 'Công khai' : ''}`)
  })

  it('renders a button with the tag badge and group class when there is no `to`', () => {
    const w = render({ tag: 'Riêng tư' })
    expect(w.find('button').classes()).toContain('group')
    expect(w.text()).toContain('Riêng tư')
  })
})
