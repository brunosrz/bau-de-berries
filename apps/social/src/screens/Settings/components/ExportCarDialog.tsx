import {useState} from 'react'
import {View} from 'react-native'
import {Trans, useLingui} from '@lingui/react/macro'

import {socialRequest} from '#/lib/baudeberries'
import {saveBytesToDisk} from '#/lib/media/manip'
import {useSession} from '#/state/session'
import {atoms as a, web} from '#/alf'
import {Button, ButtonIcon, ButtonText} from '#/components/Button'
import * as Dialog from '#/components/Dialog'
import {Download_Stroke2_Corner0_Rounded as DownloadIcon} from '#/components/icons/Download'
import {Loader} from '#/components/Loader'
import * as Toast from '#/components/Toast'
import {Text} from '#/components/Typography'

type ExportPage = {lines: string[]; stage: number | null; cursor: string | null}

export function ExportCarDialog({control}: {control: Dialog.DialogControlProps}) {
  const {t} = useLingui()
  const {currentAccount} = useSession()
  const [loading, setLoading] = useState<'repo' | 'chat' | false>(false)

  async function download(kind: 'repo' | 'chat') {
    if (!currentAccount) return
    setLoading(kind)
    try {
      const {accountSession} = await socialRequest<import('@baudeberries/types/graphql').SocialSessionQuery>('SocialSession')
      if (!accountSession.account || !accountSession.csrfToken) throw new Error('UNAUTHENTICATED')
      if (kind === 'repo') {
        // CAR é uma resposta binária; o identificador público é o handle do Baú.
        const api = (process.env.EXPO_PUBLIC_API_URL || 'https://api.baudeberries.com').replace(/\/$/, '')
        const url = new URL(api + '/xrpc/com.atproto.sync.getRepo')
        url.searchParams.set('did', currentAccount.handle)
        const response = await fetch(url)
        if (!response.ok) throw new Error('EXPORT_FAILED')
        await saveBytesToDisk('repo.car', new Uint8Array(await response.arrayBuffer()), 'application/vnd.ipld.car')
      } else {
        let stage: number | null = 0
        let cursor = '0'
        const lines: string[] = []
        while (stage !== null) {
          const result: {socialGraph: ExportPage} = await socialRequest('SocialGraph', {
            method: 'account.exportChatPage', input: {stage, cursor},
          }, accountSession.csrfToken)
          const page = result.socialGraph
          if (page.stage === stage && page.cursor === cursor) throw new Error('EXPORT_CURSOR_STALLED')
          lines.push(...page.lines)
          stage = page.stage
          cursor = page.cursor ?? '0'
        }
        await saveBytesToDisk('chat.jsonl', new TextEncoder().encode(lines.join('\n') + '\n'), 'application/jsonl')
      }
      Toast.show(t`File saved successfully!`)
    } catch {
      Toast.show(t`Error occurred while saving file`, {type: 'error'})
    } finally {
      setLoading(false)
    }
  }

  return (
    <Dialog.Outer control={control} preventDismiss={!!loading}>
      <Dialog.Handle />
      <Dialog.ScrollableInner label={t`Export my profile data`} style={web({maxWidth: 500})}>
        <View style={[a.gap_lg]}>
          <Text style={[a.text_2xl, a.font_bold]}><Trans>Export my profile data</Trans></Text>
          <Button color="primary" size="large" label={t`Download profile data`} disabled={!!loading}
            onPress={() => void download('repo')}>
            <ButtonIcon icon={loading === 'repo' ? Loader : DownloadIcon} />
            <ButtonText><Trans>Download profile data</Trans></ButtonText>
          </Button>
          <Text style={[a.text_2xl, a.font_bold]}><Trans>Export my chat data</Trans></Text>
          <Button color="primary" size="large" label={t`Download chat data`} disabled={!!loading}
            onPress={() => void download('chat')}>
            <ButtonIcon icon={loading === 'chat' ? Loader : DownloadIcon} />
            <ButtonText><Trans>Download chat data</Trans></ButtonText>
          </Button>
        </View>
        <Dialog.Close />
      </Dialog.ScrollableInner>
    </Dialog.Outer>
  )
}
