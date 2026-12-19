import {useState} from 'react'
import {View} from 'react-native'
import {Trans, useLingui} from '@lingui/react/macro'

import {socialRequest} from '#/lib/baudeberries'
import {useSocialMessageLocale} from '#/lib/social-message-locale'
import * as messages from '#/paraglide/messages.js'
import {useSession, useSessionApi} from '#/state/session'
import {atoms as a, web} from '#/alf'
import {Button, ButtonText} from '#/components/Button'
import * as Dialog from '#/components/Dialog'
import * as TextField from '#/components/forms/TextField'
import {PasswordField} from '#/components/forms/PasswordField'
import * as Toast from '#/components/Toast'
import {Text} from '#/components/Typography'
import {ErrorMessage} from '#/view/com/util/error/ErrorMessage'

export function DeleteAccountDialog({control}: {control: Dialog.DialogControlProps}) {
  const {t} = useLingui()
  const locale = useSocialMessageLocale()
  const {currentAccount} = useSession()
  const {logoutCurrentAccount} = useSessionApi()
  const [sent, setSent] = useState(false)
  const [token, setToken] = useState('')
  const [password, setPassword] = useState('')
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')

  function reset() {
    setSent(false)
    setToken('')
    setPassword('')
    setError('')
  }

  async function submit() {
    setBusy(true)
    setError('')
    try {
      const {accountSession} = await socialRequest<import('@baudeberries/types/graphql').SocialSessionQuery>('SocialSession')
      if (!accountSession.account || !accountSession.csrfToken) throw new Error('UNAUTHENTICATED')
      await socialRequest('SocialGraph', {
        method: sent ? 'account.delete' : 'account.requestDeletion',
        input: sent ? {token: token.trim(), password} : {},
      }, accountSession.csrfToken)
      if (!sent) {
        setSent(true)
      } else {
        control.close(() => {
          logoutCurrentAccount('Settings')
          Toast.show(t`Your account has been deleted, see ya! ✌️`)
        })
      }
    } catch (e) {
      setError(e instanceof Error && e.message === 'INVALID_PASSWORD'
        ? t`Invalid password` : t`Something went wrong, please try again`)
    } finally {
      setBusy(false)
    }
  }

  return (
    <Dialog.Outer control={control} preventDismiss={busy} onClose={reset}>
      <Dialog.Handle />
      <Dialog.ScrollableInner label={t`Delete account`} style={web({maxWidth: 440})}>
        <View style={[a.gap_lg]}>
          <Text style={[a.font_bold, a.text_2xl]}><Trans>Delete account</Trans></Text>
          <Text>{messages.social_account_delete_notice({}, {locale})}</Text>
          {currentAccount?.email ? <Text>{currentAccount.email}</Text> : null}
          {error ? <ErrorMessage message={error} /> : null}
          {sent ? <>
            <View>
              <TextField.LabelText><Trans>Confirmation code</Trans></TextField.LabelText>
              <TextField.Root>
                <TextField.Input label={t`Confirmation code`} value={token} onChangeText={setToken}
                  autoCapitalize="none" autoCorrect={false} />
              </TextField.Root>
            </View>
            <View>
              <TextField.LabelText><Trans>Password</Trans></TextField.LabelText>
              <PasswordField label={t`Enter your password`} value={password} onChangeText={setPassword} />
            </View>
          </> : null}
          <Button color={sent ? 'negative' : 'primary'} size="large"
            label={sent ? t`Yes, delete my account` : t`Send code`}
            disabled={busy || (sent && !token.trim())} onPress={() => void submit()}>
            <ButtonText>{sent ? t`Yes, delete my account` : t`Send code`}</ButtonText>
          </Button>
          {sent ? <Button color="secondary" size="large" label={t`Send code`} disabled={busy}
            onPress={() => {setSent(false); setToken(''); setError('')}}>
            <ButtonText><Trans>Send code</Trans></ButtonText>
          </Button> : null}
          <Button color="secondary" size="large" label={t`Cancel`} disabled={busy}
            onPress={() => {reset(); control.close()}}><ButtonText><Trans>Cancel</Trans></ButtonText></Button>
        </View>
      </Dialog.ScrollableInner>
    </Dialog.Outer>
  )
}
