import {useState} from 'react'
import {View} from 'react-native'
import {Trans, useLingui} from '@lingui/react/macro'
import {useQueryClient} from '@tanstack/react-query'

import {socialRequest} from '#/lib/baudeberries'
import {useSession, useSessionApi} from '#/state/session'
import {atoms as a, web} from '#/alf'
import {Button, ButtonText} from '#/components/Button'
import * as Dialog from '#/components/Dialog'
import * as TextField from '#/components/forms/TextField'
import {ErrorMessage} from '#/view/com/util/error/ErrorMessage'
import {Text} from '#/components/Typography'

const suffix = '.social.baudeberries.com'

export function ChangeHandleDialog({control}: {control: Dialog.DialogControlProps}) {
  const {t} = useLingui()
  const {currentAccount} = useSession()
  const {refreshSession} = useSessionApi()
  const queries = useQueryClient()
  const [value, setValue] = useState('')
  const [error, setError] = useState('')
  const [busy, setBusy] = useState(false)

  async function save() {
    const label = value.trim().toLowerCase()
    if (!/^[a-z0-9](?:[a-z0-9-]{1,61}[a-z0-9])$/.test(label)) {
      setError(t`⚠Invalid Handle`)
      return
    }
    setBusy(true)
    setError('')
    try {
      const {accountSession} = await socialRequest<import('@baudeberries/types/graphql').SocialSessionQuery>('SocialSession')
      if (!accountSession.account || !accountSession.csrfToken) throw new Error('UNAUTHENTICATED')
      await socialRequest('SocialGraph', {
        method: 'account.updateHandle', input: {handle: label + suffix},
      }, accountSession.csrfToken)
      await refreshSession()
      await queries.invalidateQueries()
      control.close()
    } catch (e) {
      setError(e instanceof Error && e.message === 'HANDLE_UNAVAILABLE'
        ? t`⚠Invalid Handle` : t`Something went wrong, please try again`)
    } finally {
      setBusy(false)
    }
  }

  return (
    <Dialog.Outer control={control} preventDismiss={busy} onClose={() => {setValue(''); setError('')}}>
      <Dialog.Handle />
      <Dialog.ScrollableInner label={t`Change Handle`} style={web({maxWidth: 400})}>
        <View style={[a.gap_lg]}>
          <Text style={[a.font_bold, a.text_2xl]}><Trans>Change Handle</Trans></Text>
          {error ? <ErrorMessage message={error} /> : null}
          <Text>{currentAccount?.handle}</Text>
          <View>
            <TextField.LabelText><Trans>Handle</Trans></TextField.LabelText>
            <TextField.Root>
              <TextField.Input label={t`Handle`} value={value} onChangeText={setValue}
                autoCapitalize="none" autoCorrect={false} />
            </TextField.Root>
            <Text>{suffix}</Text>
          </View>
          <Button label={t`Save changes`} color="primary" size="large" disabled={busy}
            onPress={() => void save()}><ButtonText><Trans>Save changes</Trans></ButtonText></Button>
          <Button label={t`Cancel`} color="secondary" size="large" disabled={busy}
            onPress={() => control.close()}><ButtonText><Trans>Cancel</Trans></ButtonText></Button>
        </View>
      </Dialog.ScrollableInner>
    </Dialog.Outer>
  )
}
