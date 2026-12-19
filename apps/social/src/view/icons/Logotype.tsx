import {Text} from 'react-native'
import {type PathProps, type SvgProps} from 'react-native-svg'
import {usePalette} from '#/lib/hooks/usePalette'

export function Logotype({fill, width = 120}: {fill?: PathProps['fill']} & SvgProps) {
  const palette = usePalette('default')
  const size = typeof width === 'number' ? width : Number.parseInt(String(width), 10) || 120
  return (
    <Text numberOfLines={1} style={{color: fill || palette.text.color, fontSize: size / 8, fontWeight: '700'}}>
      Baú de Berries
    </Text>
  )
}
