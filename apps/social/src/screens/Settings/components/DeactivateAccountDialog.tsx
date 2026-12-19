import {useState} from 'react'
import {View} from 'react-native'
import {Trans, useLingui} from '@lingui/react/macro'

import {socialRequest} from '#/lib/baudeberries'
import {useSocialMessageLocale} from '#/lib/social-message-locale'
import * as messages from '#/paraglide/messages.js'
import {useSessionApi} from '#/state/session'
import {atoms as a, web} from '#/alf'
import {Button, ButtonText} from '#/components/Button'
import * as Dialog from '#/components/Dialog'
import {Text} from '#/components/Typography'
import {ErrorMessage} from '#/view/com/util/error/ErrorMessage'

export function DeactivateAccountDialog({control}: {control: Dialog.DialogControlProps}) {
  const {t} = useLingui()
  const locale = useSocialMessageLocale()
  const {logoutCurrentAccount} = useSessionApi()
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')

  async function deactivate() {
    setBusy(true)
    setError('')
    try {
      const {accountSession} = await socialRequest<import('@baudeberries/types/graphql').SocialSessionQuery>('SocialSession')
      if (!accountSession.account || !accountSession.csrfToken) throw new Error('UNAUTHENTICATED')
      await socialRequest('SocialGraph', {method: 'account.deactivate', input: {}}, accountSession.csrfToken)
      control.close(() => logoutCurrentAccount('Deactivated'))
    } catch {
      setError(t`Something went wrong, please try again`)
    } finally {
      setBusy(false)
    }
  }

  return (
    <Dialog.Outer control={control} preventDismiss={busy} onClose={() => setError('')}>
      <Dialog.Handle />
      <Dialog.ScrollableInner label={t`Deactivate account`} style={web({maxWidth: 440})}>
        <View style={[a.gap_lg]}>
          <Text style={[a.font_bold, a.text_2xl]}><Trans>Deactivate account</Trans></Text>
          <Text>{messages.social_account_deactivate_notice({}, {locale})}</Text>
          {error ? <ErrorMessage message={error} /> : null}
          <Button color="negative" size="large" label={t`Yes, deactivate`} disabled={busy} onPress={() => void deactivate()}>
            <ButtonText><Trans>Yes, deactivate</Trans></ButtonText>
          </Button>
          <Button color="secondary" size="large" label={t`Cancel`} disabled={busy} onPress={() => control.close()}>
            <ButtonText><Trans>Cancel</Trans></ButtonText>
          </Button>
        </View>
      </Dialog.ScrollableInner>
    </Dialog.Outer>
  )
}
