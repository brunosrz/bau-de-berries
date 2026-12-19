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
import {ErrorMessage} from '#/view/com/util/error/ErrorMessage'
import * as Toast from '#/components/Toast'
import {Text} from '#/components/Typography'

type Stage = 'request' | 'initial' | 'update' | 'confirm'

export function ChangeEmailDialog({control, verify = false}: {
  control: Dialog.DialogControlProps
  verify?: boolean
}) {
  const {t} = useLingui()
  const locale = useSocialMessageLocale()
  const {currentAccount} = useSession()
  const {logoutCurrentAccount} = useSessionApi()
  const [stage, setStage] = useState<Stage>('request')
  const [email, setEmail] = useState('')
  const [token, setToken] = useState('')
  const [error, setError] = useState('')
  const [busy, setBusy] = useState(false)

  async function submit() {
    if (!currentAccount || ((stage === 'update' || stage === 'initial') && !email.trim()) || (stage === 'update' && !token.trim()) ||
      (stage === 'confirm' && !token.trim())) return
    setBusy(true)
    setError('')
    try {
      const session = await socialRequest<import('@baudeberries/types/graphql').SocialSessionQuery>('SocialSession')
      if (!session.accountSession.account || !session.accountSession.csrfToken) throw new Error('UNAUTHENTICATED')
      const call = (method: string, input: Record<string, unknown>) =>
        socialRequest('SocialGraph', {method, input}, session.accountSession.csrfToken)
      if (stage === 'request' && !currentAccount.email) {
        setStage('initial')
      } else if (stage === 'initial') {
        await call('requestInitialEmail', {email: email.trim()})
        setStage('confirm')
      } else if (stage === 'request') {
        await call(verify ? 'requestEmailConfirmation' : 'requestEmailUpdate', {})
        if (verify) setEmail(currentAccount.email ?? '')
        setStage(verify ? 'confirm' : 'update')
      } else if (stage === 'update') {
        await call('updateEmail', {email: email.trim(), token: token.trim()})
        setToken('')
        setStage('confirm')
      } else {
        await call('confirmEmail', {email: email.trim(), token: token.trim()})
        setToken('')
        control.close(() => {
          logoutCurrentAccount('Settings')
          Toast.show(messages.social_email_updated({}, {locale}), {type: 'success'})
        })
      }
    } catch {
      setError(t`Something went wrong, please try again`)
    } finally {
      setBusy(false)
    }
  }

  return (
    <Dialog.Outer control={control} preventDismiss={busy} onClose={() => {
      setStage('request')
      setToken('')
      setEmail('')
      setError('')
    }}>
      <Dialog.Handle />
      <Dialog.ScrollableInner label={t`Update email`} style={web({maxWidth: 400})}>
        <View style={[a.gap_lg]}>
          <Text style={[a.font_bold, a.text_2xl]}>{verify ? t`Verify your email` : t`Update email`}</Text>
          {error ? <ErrorMessage message={error} /> : null}
          {stage === 'confirm' ? (
            <Text>{email}</Text>
          ) : null}
          {stage === 'update' || stage === 'initial' ? (
            <View>
              <TextField.LabelText><Trans>New email address</Trans></TextField.LabelText>
              <TextField.Root>
                <TextField.Input label={t`New email address`} value={email} onChangeText={setEmail}
                  keyboardType="email-address" autoCapitalize="none" autoComplete="email" />
              </TextField.Root>
            </View>
          ) : null}
          {stage === 'update' || stage === 'confirm' ? (
            <View>
              <TextField.LabelText><Trans>Confirmation code</Trans></TextField.LabelText>
              <TextField.Root>
                <TextField.Input label={t`Confirmation code`} value={token} onChangeText={setToken}
                  autoCapitalize="none" autoCorrect={false} />
              </TextField.Root>
            </View>
          ) : null}
          <Button label={stage === 'request' || stage === 'initial' ? t`Send code` : t`Confirm`} color="primary"
            size="large" disabled={busy} onPress={() => void submit()}>
            <ButtonText>{stage === 'request' || stage === 'initial' ? t`Send code` : t`Confirm`}</ButtonText>
          </Button>
          <Button label={t`Cancel`} color="secondary" size="large" disabled={busy}
            onPress={() => {setStage('request'); setToken(''); setEmail(''); setError(''); control.close()}}>
            <ButtonText><Trans>Cancel</Trans></ButtonText>
          </Button>
        </View>
      </Dialog.ScrollableInner>
    </Dialog.Outer>
  )
}
