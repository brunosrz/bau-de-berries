import {Image} from 'expo-image'
import {type PathProps, type SvgProps} from 'react-native-svg'

export function Logomark({
  width = 32,
  style,
}: {fill?: PathProps['fill']} & SvgProps) {
  const size = typeof width === 'number' ? width : Number.parseInt(String(width), 10) || 32
  return (
    <Image
      source={require('../../../public/brand-logo.png')}
      accessibilityLabel="Baú de Berries"
      contentFit="contain"
      style={[{width: size, height: size}, style as never]}
    />
  )
}
