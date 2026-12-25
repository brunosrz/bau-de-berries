import {type Messages} from '@lingui/core'

import {brandMessages} from './brand-messages'
import {socialTitle} from '../lib/strings/headings'

describe('marca do Social', () => {
  it('mantém títulos e contagens de notificações', () => {
    expect(socialTitle('Seguindo')).toBe('Seguindo — Baú de Berries Social')
    expect(socialTitle('Seguindo', '3')).toBe('(3) Seguindo — Baú de Berries Social')
  })

  it('preserva IDs e parâmetros das traduções', () => {
    const messages = {
      title: ['Bluesky Social'],
      message: ['Join Bluesky, ', ['name'], '!'],
      plural: ['Bluesky ', ['count', 'plural', {one: ['one'], other: ['many']}]],
    } as unknown as Messages
    expect(brandMessages(messages)).toEqual({
      title: ['Baú de Berries Social'],
      message: ['Join Baú de Berries Social, ', ['name'], '!'],
      plural: ['Baú de Berries Social ', ['count', 'plural', {one: ['one'], other: ['many']}]],
    })
    expect(messages.title).toEqual(['Bluesky Social'])
  })

  it('não altera identificadores técnicos', () => {
    const messages = {url: ['xyz.blueskyweb.app']} as unknown as Messages
    expect(brandMessages(messages)).toEqual(messages)
  })
})
