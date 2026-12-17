import { useCallback, useEffect, useState } from 'react';
import {
  ActivityIndicator,
  Alert,
  Image,
  Linking,
  Pressable,
  SafeAreaView,
  ScrollView,
  StyleSheet,
  Text,
  TextInput,
  View,
} from 'react-native';
import * as ImagePicker from 'expo-image-picker';
import { m } from '../src/paraglide/messages';
import type {
  SocialFeedQuery,
  SocialSessionQuery,
  SocialProfileQuery,
  SocialSearchQuery,
  SocialNotificationsQuery,
  SocialCommentsQuery,
} from '@baudeberries/types/graphql';
import { operations } from './operations.generated';
import { NativeMarkdown } from './NativeMarkdown';

type Session = SocialSessionQuery['accountSession'];
type Post = SocialFeedQuery['socialPosts']['nodes'][number];
type Profile = SocialProfileQuery['socialProfile']['profile'];
type Person = SocialSearchQuery['socialSearch']['people'][number];
type Notification =
  SocialNotificationsQuery['socialNotifications']['nodes'][number];
type Comment = SocialCommentsQuery['socialComments'][number];
type Screen =
  | 'home'
  | 'search'
  | 'saved'
  | 'notifications'
  | 'profile'
  | 'post'
  | 'account';
const api = (
  process.env.EXPO_PUBLIC_API_URL || 'https://api.baudeberries.com'
).replace(/\/$/, '');
const emptySession: Session = { account: null, csrfToken: null };
const termsVersion = '2026-12-08';

async function query<T>(
  name: keyof typeof operations,
  variables: Record<string, unknown> = {},
  csrf?: string | null,
): Promise<T> {
  const response = await fetch(api + '/graphql', {
    method: 'POST',
    credentials: 'include',
    headers: {
      'Content-Type': 'application/json',
      ...(csrf ? { 'X-CSRF-Token': csrf } : {}),
    },
    body: JSON.stringify({
      query: operations[name],
      operationName: name,
      variables,
    }),
  });
  const result: { data?: T; errors?: unknown[] } = await response.json();
  if (!response.ok || result.errors?.length || !result.data)
    throw new Error('GraphQL');
  return result.data;
}

function Action({ label, onPress }: { label: string; onPress: () => void }) {
  return (
    <Pressable
      accessibilityRole="button"
      style={styles.action}
      onPress={onPress}
    >
      <Text style={styles.text}>{label}</Text>
    </Pressable>
  );
}
function Field({
  label,
  value,
  onChange,
  secret = false,
  multiline = false,
  confirmation = false,
}: {
  label: string;
  value: string;
  onChange: (value: string) => void;
  secret?: boolean;
  multiline?: boolean;
  confirmation?: boolean;
}) {
  const [visible, setVisible] = useState(false);
  const toggle = confirmation
    ? visible
      ? m.social_password_confirmation_hide()
      : m.social_password_confirmation_show()
    : visible
      ? m.social_password_hide()
      : m.social_password_show();
  return (
    <View>
      <Text style={styles.muted}>{label}</Text>
      <View style={styles.row}>
        <TextInput
          accessibilityLabel={label}
          style={[
            styles.input,
            styles.fieldInput,
            multiline && styles.multiline,
          ]}
          value={value}
          onChangeText={onChange}
          secureTextEntry={secret && !visible}
          multiline={multiline}
          autoCapitalize="none"
        />
        {secret && (
          <Pressable
            accessibilityRole="button"
            accessibilityLabel={toggle}
            style={styles.action}
            onPress={() => setVisible(!visible)}
          >
            <Text style={styles.text}>{visible ? '◉' : '◎'}</Text>
          </Pressable>
        )}
      </View>
    </View>
  );
}
function Avatar({ url, name }: { url?: string | null; name: string }) {
  return url ? (
    <Image source={{ uri: url }} style={styles.avatar} />
  ) : (
    <View style={[styles.avatar, styles.initial]}>
      <Text style={styles.text}>{name.trim().slice(0, 1).toUpperCase()}</Text>
    </View>
  );
}

export default function SocialApp() {
  const [screen, setScreen] = useState<Screen>('home');
  const [session, setSession] = useState<Session>(emptySession);
  const [posts, setPosts] = useState<Post[]>([]);
  const [people, setPeople] = useState<Person[]>([]);
  const [profile, setProfile] = useState<Profile | null>(null);
  const [post, setPost] = useState<Post | null>(null);
  const [comments, setComments] = useState<Comment[]>([]);
  const [notifications, setNotifications] = useState<Notification[]>([]);
  const [target, setTarget] = useState('');
  const [search, setSearch] = useState('');
  const [term, setTerm] = useState('');
  const [feed, setFeed] = useState('all');
  const [cursor, setCursor] = useState<string | null>(null);
  const [title, setTitle] = useState('');
  const [body, setBody] = useState('');
  const [reply, setReply] = useState('');
  const [email, setEmail] = useState('');
  const [password, setPassword] = useState('');
  const [name, setName] = useState('');
  const [register, setRegister] = useState(false);
  const [consent, setConsent] = useState(false);
  const [age, setAge] = useState(false);
  const [confirmation, setConfirmation] = useState('');
  const [editing, setEditing] = useState(false);
  const [bio, setBio] = useState('');
  const [location, setLocation] = useState('');
  const [website, setWebsite] = useState('');
  const [report, setReport] = useState('');
  const [reportId, setReportId] = useState('');
  const [busy, setBusy] = useState(false);
  const [revision, setRevision] = useState(0);
  const [error, setError] = useState(false);
  const [notice, setNotice] = useState('');
  const refresh = useCallback(() => setRevision((n) => n + 1), []);
  const run = async (task: () => Promise<void>) => {
    if (busy) return;
    setBusy(true);
    setError(false);
    setNotice('');
    try {
      await task();
    } catch {
      setError(true);
    } finally {
      setBusy(false);
    }
  };
  useEffect(() => {
    let active = true;
    query<{ accountSession: Session }>('SocialSession')
      .then((r) => {
        if (active) setSession(r.accountSession);
      })
      .catch(() => {});
    return () => {
      active = false;
    };
  }, [revision]);
  useEffect(() => {
    const exchange = (url: string | null | undefined) => {
      if (!url?.startsWith('baudeberries-social://auth/callback?')) return;
      const code = new URL(url).searchParams.get('code');
      if (!code) return;
      void fetch(api + '/auth/mobile/exchange', {
        method: 'POST',
        credentials: 'include',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ code }),
      })
        .then((r) => {
          if (!r.ok) throw new Error('auth');
          setScreen('home');
          refresh();
        })
        .catch(() => setError(true));
    };
    void Linking.getInitialURL().then(exchange);
    const sub = Linking.addEventListener('url', ({ url }) => exchange(url));
    return () => sub.remove();
  }, [refresh]);
  useEffect(() => {
    let active = true;
    setPosts([]);
    setPeople([]);
    setProfile(null);
    setPost(null);
    setComments([]);
    setNotifications([]);
    setCursor(null);
    const load = async () => {
      if (screen === 'home' || screen === 'saved') {
        if ((screen === 'saved' || feed === 'following') && !session.account)
          return;
        const r = await query<SocialFeedQuery>('SocialFeed', {
          first: 10,
          feed: screen === 'saved' ? 'bookmarks' : feed === 'all' ? null : feed,
        });
        if (active) {
          setPosts(r.socialPosts.nodes);
          setCursor(r.socialPosts.pageInfo.endCursor);
        }
      } else if (screen === 'search' && term.length >= 2) {
        const r = await query<SocialSearchQuery>('SocialSearch', {
          query: term,
        });
        if (active) {
          setPosts(r.socialSearch.posts.nodes);
          setPeople(r.socialSearch.people);
        }
      } else if (screen === 'profile' && target) {
        const r = await query<SocialProfileQuery>('SocialProfile', {
          handle: target,
        });
        if (active) {
          setProfile(r.socialProfile.profile);
          setPosts(r.socialProfile.posts.nodes);
        }
      } else if (screen === 'post' && target) {
        const [p, c] = await Promise.all([
          query<{ socialPost: Post }>('SocialPost', { id: target }),
          query<SocialCommentsQuery>('SocialComments', { id: target }),
        ]);
        if (active) {
          setPost(p.socialPost);
          setComments(c.socialComments);
        }
      } else if (screen === 'notifications' && session.account) {
        const r = await query<SocialNotificationsQuery>('SocialNotifications');
        if (active) setNotifications(r.socialNotifications.nodes);
      }
    };
    void load().catch(() => {
      if (active) setError(true);
    });
    return () => {
      active = false;
    };
  }, [screen, target, term, feed, session.account?.id, revision]);
  const go = (next: Screen, id = '') => {
    setError(false);
    setNotice('');
    setEditing(false);
    setReportId('');
    setTarget(id);
    setScreen(next);
  };
  const protectedAction = (task: () => Promise<void>) => {
    if (!session.csrfToken) {
      go('account');
      return;
    }
    void run(task);
  };
  const interact = (id: string, kind: string, enabled: boolean) =>
    protectedAction(async () => {
      await query(
        'SocialInteraction',
        { id, kind, enabled },
        session.csrfToken,
      );
      refresh();
    });
  const relationship = (id: string, kind: string, enabled: boolean) =>
    protectedAction(async () => {
      await query(
        'SocialRelationship',
        { id, kind, enabled },
        session.csrfToken,
      );
      refresh();
    });
  const renderPost = (item: Post) => (
    <View key={item.id} style={styles.card}>
      <Pressable
        onPress={() =>
          item.authorAccountId && go('profile', item.authorAccountId)
        }
      >
        <Text style={styles.muted}>{item.authorDisplayName}</Text>
      </Pressable>
      <Pressable onPress={() => go('post', item.id)}>
        <Text style={styles.heading}>{item.title}</Text>
      </Pressable>
      <NativeMarkdown text={item.bodyMarkdown} />
      <Action label={m.social_reply()} onPress={() => go('post', item.id)} />
      <Action
        label={item.viewerHasReposted ? m.social_unrepost() : m.social_repost()}
        onPress={() => interact(item.id, 'repost', !item.viewerHasReposted)}
      />
      <Action
        label={m.social_like()}
        onPress={() => interact(item.id, 'reaction', !item.viewerReaction)}
      />
      <Action
        label={
          item.viewerHasBookmarked
            ? m.social_unsave_post()
            : m.social_save_post()
        }
        onPress={() => interact(item.id, 'bookmark', !item.viewerHasBookmarked)}
      />
      {session.account?.id === item.authorAccountId ? (
        <Action
          label={m.social_delete()}
          onPress={() =>
            Alert.alert(m.social_delete_confirm(), '', [
              { text: m.social_cancel(), style: 'cancel' },
              {
                text: m.social_delete(),
                style: 'destructive',
                onPress: () =>
                  protectedAction(async () => {
                    await query(
                      'SocialDeletePost',
                      { id: item.id },
                      session.csrfToken,
                    );
                    go('home');
                    refresh();
                  }),
              },
            ])
          }
        />
      ) : (
        <Action
          label={m.social_report_post()}
          onPress={() =>
            session.account ? setReportId(item.id) : go('account')
          }
        />
      )}
      {reportId === item.id && (
        <View>
          <Field
            label={m.social_report_reason_label()}
            value={report}
            onChange={setReport}
            multiline
          />
          <Action
            label={m.social_report_submit()}
            onPress={() =>
              protectedAction(async () => {
                await query(
                  'SocialReportPost',
                  { id: item.id, reason: report },
                  session.csrfToken,
                );
                setReport('');
                setReportId('');
                setNotice(m.social_report_success());
              })
            }
          />
        </View>
      )}
    </View>
  );
  const login = () =>
    void run(async () => {
      const response = await fetch(api + '/auth/email/login', {
        method: 'POST',
        credentials: 'include',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ email, password }),
      });
      if (!response.ok) throw new Error('login');
      const data: Session = await response.json();
      setSession(data);
      setPassword('');
      go('home');
      refresh();
    });
  const oauth = (provider: 'google' | 'github') => {
    if (register && (!consent || !age)) {
      setError(true);
      return;
    }
    const params = new URLSearchParams({
      mobileApp: 'social',
      returnTo: 'https://www.baudeberries.com',
      returnPath: '/',
    });
    if (register) {
      params.set('ageConfirmed', '1');
      params.set('termsVersion', termsVersion);
    }
    void Linking.openURL(
      api + '/auth/' + provider + '/start?' + params.toString(),
    ).catch(() => setError(true));
  };
  return (
    <SafeAreaView style={styles.root}>
      <ScrollView
        keyboardShouldPersistTaps="handled"
        contentContainerStyle={styles.content}
      >
        <Text style={styles.heading}>{m.social_title()}</Text>
        <View style={styles.row}>
          <Action label={m.social_home()} onPress={() => go('home')} />
          <Action label={m.social_search()} onPress={() => go('search')} />
          <Action label={m.social_saved()} onPress={() => go('saved')} />
          <Action
            label={m.social_notifications()}
            onPress={() => go('notifications')}
          />
          <Action
            label={session.account?.displayName || m.social_login()}
            onPress={() =>
              go(
                session.account ? 'profile' : 'account',
                session.account?.id || '',
              )
            }
          />
        </View>
        {error && (
          <Text accessibilityRole="alert" style={styles.error}>
            {m.social_error()}
          </Text>
        )}
        {!!notice && (
          <Text accessibilityRole="alert" style={styles.text}>
            {notice}
          </Text>
        )}
        {busy && <ActivityIndicator />}
        {screen === 'home' && (
          <>
            <View style={styles.row}>
              <Action label={m.social_all()} onPress={() => setFeed('all')} />
              <Action
                label={m.social_following()}
                onPress={() => setFeed('following')}
              />
            </View>
            {session.account && (
              <View style={styles.card}>
                <Field
                  label={m.social_title_field()}
                  value={title}
                  onChange={setTitle}
                />
                <Field
                  label={m.social_post_body_label()}
                  value={body}
                  onChange={setBody}
                  multiline
                />
                <Action
                  label={m.social_media_select()}
                  onPress={() =>
                    protectedAction(async () => {
                      const result = await ImagePicker.launchImageLibraryAsync({
                        mediaTypes: ['images'],
                      });
                      if (result.canceled || !result.assets[0]) return;
                      const asset = result.assets[0];
                      const form = new FormData();
                      form.append('file', {
                        uri: asset.uri,
                        name: asset.fileName || 'image.jpg',
                        type: asset.mimeType || 'image/jpeg',
                      } as unknown as Blob);
                      const response = await fetch(api + '/social/media', {
                        method: 'POST',
                        credentials: 'include',
                        headers: { 'X-CSRF-Token': session.csrfToken || '' },
                        body: form,
                      });
                      const data: { url?: string } = await response.json();
                      if (!response.ok || !data.url?.startsWith('https://'))
                        throw new Error('upload');
                      setBody(
                        (current) => current + '\n\n![](' + data.url + ')',
                      );
                    })
                  }
                />
                <Action
                  label={m.social_publish()}
                  onPress={() =>
                    protectedAction(async () => {
                      await query(
                        'SocialCreatePost',
                        { input: { title, bodyMarkdown: body } },
                        session.csrfToken,
                      );
                      setTitle('');
                      setBody('');
                      refresh();
                    })
                  }
                />
              </View>
            )}
          </>
        )}
        {screen === 'search' && (
          <View>
            <Field
              label={m.social_search()}
              value={search}
              onChange={setSearch}
            />
            <Action
              label={m.social_search()}
              onPress={() => setTerm(search.trim())}
            />
            {people.map((p) => (
              <Action
                key={p.id}
                label={p.displayName}
                onPress={() => go('profile', p.id)}
              />
            ))}
          </View>
        )}
        {screen === 'profile' && profile && (
          <View style={styles.card}>
            <Avatar url={profile.avatarUrl} name={profile.displayName} />
            <Text style={styles.heading}>{profile.displayName}</Text>
            <Text style={styles.muted}>@{profile.handle}</Text>
            <Text style={styles.text}>{profile.bio}</Text>
            <Text style={styles.muted}>
              {profile.followerCount} {m.social_followers()} ·{' '}
              {profile.followingCount} {m.social_following()}
            </Text>
            {session.account?.id === profile.id ? (
              <>
                <Action
                  label={m.social_logout()}
                  onPress={() => go('account')}
                />
                <Action
                  label={m.social_edit_profile()}
                  onPress={() => {
                    setName(profile.displayName);
                    setBio(profile.bio);
                    setLocation(profile.location);
                    setWebsite(profile.websiteUrl || '');
                    setEditing(!editing);
                  }}
                />
                {editing && (
                  <>
                    <Field
                      label={m.social_display_name_label()}
                      value={name}
                      onChange={setName}
                    />
                    <Field
                      label={m.social_profile_bio()}
                      value={bio}
                      onChange={setBio}
                      multiline
                    />
                    <Field
                      label={m.social_location()}
                      value={location}
                      onChange={setLocation}
                    />
                    <Field
                      label={m.social_website()}
                      value={website}
                      onChange={setWebsite}
                    />
                    <Action
                      label={m.social_save_changes()}
                      onPress={() =>
                        protectedAction(async () => {
                          await query(
                            'SocialUpdateProfile',
                            {
                              input: {
                                displayName: name,
                                bio,
                                location,
                                websiteUrl: website,
                              },
                            },
                            session.csrfToken,
                          );
                          setEditing(false);
                          refresh();
                        })
                      }
                    />
                  </>
                )}
              </>
            ) : (
              <>
                <Action
                  label={
                    profile.followedByViewer
                      ? m.social_unfollow()
                      : m.social_follow()
                  }
                  onPress={() =>
                    relationship(
                      profile.id,
                      'follow',
                      !profile.followedByViewer,
                    )
                  }
                />
                <Action
                  label={m.social_mute()}
                  onPress={() => relationship(profile.id, 'mute', true)}
                />
                <Action
                  label={m.social_block()}
                  onPress={() => relationship(profile.id, 'block', true)}
                />
              </>
            )}
          </View>
        )}
        {screen === 'post' && post && (
          <>
            {renderPost(post)}
            {comments.map((c) => (
              <View key={c.id} style={styles.card}>
                <Text style={styles.muted}>{c.authorDisplayName}</Text>
                <NativeMarkdown text={c.bodyMarkdown} />
              </View>
            ))}
            <Field
              label={m.social_reply_placeholder()}
              value={reply}
              onChange={setReply}
              multiline
            />
            <Action
              label={m.social_reply()}
              onPress={() =>
                protectedAction(async () => {
                  await query(
                    'SocialCreateComment',
                    { id: post.id, body: reply },
                    session.csrfToken,
                  );
                  setReply('');
                  refresh();
                })
              }
            />
          </>
        )}
        {screen === 'notifications' && session.account && (
          <>
            <Action
              label={m.social_mark_read()}
              onPress={() =>
                protectedAction(async () => {
                  await query('SocialReadNotifications', {}, session.csrfToken);
                  refresh();
                })
              }
            />
            {notifications.map((n) => (
              <View key={n.id} style={styles.card}>
                <Text style={styles.text}>
                  {n.actor?.displayName} · {n.kind}
                </Text>
                {n.postId && (
                  <Action
                    label={m.social_view_project()}
                    onPress={() => go('post', n.postId || '')}
                  />
                )}
              </View>
            ))}
          </>
        )}
        {screen === 'account' && session.account && (
          <Action
            label={m.social_logout()}
            onPress={() =>
              protectedAction(async () => {
                const response = await fetch(api + '/auth/logout', {
                  method: 'POST',
                  credentials: 'include',
                  headers: { 'X-CSRF-Token': session.csrfToken || '' },
                });
                if (!response.ok) throw new Error('logout');
                setSession(emptySession);
                go('home');
                refresh();
              })
            }
          />
        )}
        {screen === 'account' && !session.account && (
          <View style={styles.card}>
            <Text style={styles.heading}>
              {register ? m.social_register() : m.social_login()}
            </Text>
            {register && (
              <Field
                label={m.social_display_name_label()}
                value={name}
                onChange={setName}
              />
            )}
            <Field
              label={m.social_email_label()}
              value={email}
              onChange={setEmail}
            />
            <Field
              label={m.social_password_label()}
              value={password}
              onChange={setPassword}
              secret
            />
            {register && (
              <>
                <Field
                  label={m.social_password_confirmation_label()}
                  value={confirmation}
                  onChange={setConfirmation}
                  secret
                  confirmation
                />
                <Action
                  label={(age ? '✓ ' : '') + m.social_age_confirmation()}
                  onPress={() => setAge(!age)}
                />
                <Action
                  label={(consent ? '✓ ' : '') + m.social_terms_acceptance()}
                  onPress={() => setConsent(!consent)}
                />
                <Action
                  label={m.social_terms_link()}
                  onPress={() =>
                    void Linking.openURL('https://www.baudeberries.com/terms')
                  }
                />
                <Action
                  label={m.social_privacy_link()}
                  onPress={() =>
                    void Linking.openURL('https://www.baudeberries.com/privacy')
                  }
                />
              </>
            )}
            <Action
              label={register ? m.social_register() : m.social_login()}
              onPress={() => {
                if (!register) {
                  login();
                  return;
                }
                if (!consent || !age) {
                  setError(true);
                  return;
                }
                if (password !== confirmation) {
                  setNotice(m.social_password_confirmation_error());
                  return;
                }
                void run(async () => {
                  const response = await fetch(api + '/auth/email/register', {
                    method: 'POST',
                    credentials: 'include',
                    headers: { 'Content-Type': 'application/json' },
                    body: JSON.stringify({
                      email,
                      password,
                      displayName: name,
                      ageConfirmed: true,
                      termsAccepted: true,
                      termsVersion,
                      mobileApp: 'social',
                      confirmationSubject:
                        m.social_email_confirmation_subject(),
                      confirmationBody: m.social_email_confirmation_body({
                        verificationUrl: '{verificationUrl}',
                      }),
                    }),
                  });
                  if (!response.ok) throw new Error('register');
                  setPassword('');
                  setConfirmation('');
                  setNotice(m.social_email_sent());
                });
              }}
            />
            <Action
              label={
                register
                  ? m.social_email_existing_account()
                  : m.social_register()
              }
              onPress={() => {
                setRegister(!register);
                setConsent(false);
                setAge(false);
                setConfirmation('');
              }}
            />
            <Action label="Google" onPress={() => oauth('google')} />
            <Action label="GitHub" onPress={() => oauth('github')} />
          </View>
        )}
        {(screen === 'home' ||
          screen === 'saved' ||
          screen === 'search' ||
          screen === 'profile') &&
          posts.map(renderPost)}
        {cursor && (screen === 'home' || screen === 'saved') && (
          <Action
            label={m.social_load_more()}
            onPress={() =>
              void run(async () => {
                const r = await query<SocialFeedQuery>('SocialFeed', {
                  first: 10,
                  after: cursor,
                  feed:
                    screen === 'saved'
                      ? 'bookmarks'
                      : feed === 'all'
                        ? null
                        : feed,
                });
                setPosts((current) => [...current, ...r.socialPosts.nodes]);
                setCursor(r.socialPosts.pageInfo.endCursor);
              })
            }
          />
        )}
      </ScrollView>
    </SafeAreaView>
  );
}
const styles = StyleSheet.create({
  root: { flex: 1, backgroundColor: '#111015' },
  content: { padding: 16, gap: 12 },
  row: { flexDirection: 'row', flexWrap: 'wrap', gap: 8 },
  card: {
    borderWidth: 1,
    borderColor: '#35313e',
    backgroundColor: '#19171f',
    borderRadius: 16,
    padding: 14,
    gap: 8,
  },
  heading: { color: '#f1eef5', fontSize: 22, fontWeight: '700' },
  text: { color: '#f1eef5', fontSize: 16 },
  muted: { color: '#aba5b5', fontSize: 14 },
  error: { color: '#ffb4b4' },
  action: { padding: 10, borderRadius: 20, backgroundColor: '#25212d' },
  input: {
    color: '#f1eef5',
    borderWidth: 1,
    borderColor: '#35313e',
    borderRadius: 10,
    padding: 10,
    marginVertical: 5,
  },
  fieldInput: { flex: 1 },
  multiline: { minHeight: 80, textAlignVertical: 'top' },
  avatar: { width: 44, height: 44, borderRadius: 22 },
  initial: {
    alignItems: 'center',
    justifyContent: 'center',
    backgroundColor: '#35313e',
  },
});
