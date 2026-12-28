// Shows the clankemon that's on your desktop beside the prompt. `clankemon` says who that is and what it does, in a
// file. This only reads that file, and never knows what you work on.

import type { Register } from 'claude-code'

import { isTooNew, isWatching, start, stop, whoIsThere } from './watch.js'

/** Less than this isn't somebody anymore. */
const NARROWEST = 10
/** A baby can be smaller than its name. */
const NAME = 16

export const register: Register = on => {
  on('session.start', async ($, e, next) => {
    if (e.isInteractive && e.surface === 'terminal') {
      await $.command
        .register({
          name: 'clankemon',
          description: 'Show or hide your clankemon beside the prompt',
          argumentHint: '[on|off]',
          immediate: true,
          isTerminalOnly: true,
        })
        .catch(() => undefined)

      if ((await $.store.get('isHidden').catch(() => undefined)) !== true) {
        // Nobody waits for it at the start of a session.
        void start($)
      }
    }

    return next(e)
  })

  on('command.run', { command: 'clankemon' }, async ($, e) => {
    const isOn = isWatching()
    const isSeen = isOn && e.presentation.isFullscreen && (await whoIsThere($)) !== null
    const asked = e.args.trim()
    // When you don't see it, you want to know why, and not hide it too.
    const hide = asked === 'off' || (asked !== 'on' && isSeen)
    await $.store.set('isHidden', hide).catch(() => undefined)

    if (hide) {
      await stop($)

      return says('It’s hidden, also in new sessions. /clankemon shows it again.')
    }

    if (!isOn) {
      await start($)
    }

    if (!e.presentation.isFullscreen) {
      return says('It’s on, but it only has room in the fullscreen layout: /tui fullscreen')
    }

    if (isTooNew()) {
      return says('It’s on, but your Clankemon is newer than this. Turn it off and on in the settings of Clankemon.')
    }

    return says(
      (await whoIsThere($)) === null
        ? 'It’s on, but nobody is on your desktop. It comes by itself when Clankemon runs.'
        : 'It’s here, beside your prompt. In a narrow window, you only see its face, or nothing.',
    )
  })

  on('ui.render', { component: 'BesidePrompt' }, async ($, e, next) => {
    const who = e.surface === 'terminal' ? await whoIsThere($) : null
    const room = e.props.maxColumns

    if (e.surface !== 'terminal' || who === null || room < Math.min(who.wide, NARROWEST)) {
      return next(e)
    }
    const { Box, Client } = $.ui.resolve(e)
    const wide = Math.min(Math.max(who.wide, Math.min(Math.max(who.name.length, who.says.length), NAME)), room)

    // The box keeps its columns free beside the prompt. What's higher than the prompt floats over the conversation,
    // where that's empty.
    return (
      <Box width={wide} height={1}>
        <Box position="absolute" bottom={0} left={0}>
          <Client key="who" module="./plays.tsx" width={wide} height={who.high + 1} props={who} />
        </Box>
      </Box>
    )
  }).catch(($, e, next) => next(e))
}

/** For your eyes only: the model never reads it. */
function says(text: string) {
  return { text, isTextDisplayOnly: true } as const
}
