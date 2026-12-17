import { useState } from 'react';
import { Image, Linking, Pressable, Text, View } from 'react-native';
import { WebView } from 'react-native-webview';
import { m } from '../src/paraglide/messages';
import { youtubeVideoId } from '../web/youtube';

function Video({ id }: { id: string }) {
  const [playing, setPlaying] = useState(false);
  return playing ? (
    <View style={{ height: 220 }}>
      <WebView
        source={{ uri: 'https://www.youtube-nocookie.com/embed/' + id }}
        allowsFullscreenVideo
        onShouldStartLoadWithRequest={(request) =>
          request.url.startsWith('https://www.youtube-nocookie.com/')
        }
      />
    </View>
  ) : (
    <Pressable accessibilityRole="button" onPress={() => setPlaying(true)}>
      <Text style={{ color: '#8bd8ff' }}>{m.social_play_video()}</Text>
    </Pressable>
  );
}

/** Renderiza imagens, links e vídeos sem executar HTML fornecido por usuários. */
export function NativeMarkdown({ text }: { text: string }) {
  const parts = text.split(
    /(!?\[[^\]]*\]\(https?:\/\/[^\s)]+\)|https?:\/\/[^\s]+)/g,
  );
  return (
    <View>
      {parts.filter(Boolean).map((part, index) => {
        const match = /^(!?)\[([^\]]*)\]\((https?:\/\/[^\s)]+)\)$/.exec(part);
        const url = match?.[3] || (/^https?:\/\//.test(part) ? part : null);
        if (!url)
          return (
            <Text key={index} style={{ color: '#f1eef5' }}>
              {part}
            </Text>
          );
        const video = youtubeVideoId(url);
        if (video) return <Video key={index} id={video} />;
        if (match?.[1] && url.startsWith('https://'))
          return (
            <Image
              key={index}
              accessibilityLabel={match[2]}
              source={{ uri: url }}
              resizeMode="contain"
              style={{ width: '100%', height: 220 }}
            />
          );
        return (
          <Text
            key={index}
            style={{ color: '#8bd8ff' }}
            onPress={() => void Linking.openURL(url)}
          >
            {match?.[2] || url}
          </Text>
        );
      })}
    </View>
  );
}
