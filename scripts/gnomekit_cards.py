import json
import os
import subprocess

from test_lab import LabTest, setUpModule, pump, expected_position


class Kitt(LabTest):
    def test_cards(self):
        self.assertEqual(os.environ["HOME"], os.path.join(os.environ["GK_LAB"], "home"))
        # Provide a silent ALSA device only inside the disposable home.
        with open(os.environ["HOME"] + "/.asoundrc", "x") as audio:
            audio.write("pcm.!default { type null }\n")
        env = dict(os.environ, KITT_GNOMEKIT='1', XDG_SESSION_TYPE='wayland',
                   XDG_CURRENT_DESKTOP='GNOME')
        monitor = len(self.lab.state()['monitors']) - 1
        data = os.path.join(env['XDG_DATA_HOME'], 'kitt')
        os.makedirs(data, exist_ok=True)
        with open(os.path.join(data, 'settings.json'), 'x') as settings:
            json.dump(dict(indicator_position="bottom", indicator_monitor=monitor), settings)
        p = subprocess.Popen([env['KITT_BIN'], 'app'], env=env, stderr=subprocess.STDOUT)
        def cards(state):
            return [w for w in state['windows']
                    if w['pid'] == p.pid and w['inhibitedAtCreation']]

        try:
            self.answer('Allow')
            for name in ('Kitt', 'Kitt Dictation'):
                self.indicator(name)
            for name in ('Kitt', 'Kitt Dictation'):
                pump(.5)
                rect = self.indicator(name)['rect']
                self.lab.click_rect(rect)
                ok, s = self.lab.wait(lambda s: any(w['firstShown'] for w in cards(s)))
                self.assertTrue(ok, str(s['windows']))
                w = cards(s)[0]
                first = w['firstShown']
                expected = expected_position(rect, s['workArea'], first, 6)
                self.assertEqual((first['x'], first['y']), expected, name)
                pump(.3)
                self.assertEqual(cards(self.lab.state())[0]['positionsAfterShown'], 0, name)
                self.lab.click_rect(rect)
                self.assertTrue(self.lab.wait(lambda s: not cards(s))[0])
            # Open from the app's section, then dismiss on empty wallpaper.
            self.lab.click_rect(self.indicator('Kitt')['rect'], button=3)
            self.lab.click_rect(self.menu_item('Abrir widget')['rect'])
            self.assertTrue(self.lab.wait(lambda s: any(w['firstShown'] for w in cards(s)))[0])
            pump(.3)
            self.lab.click_rect(dict(x=400, y=800, width=10, height=10))
            self.assertTrue(self.lab.wait(lambda s: not cards(s))[0], 'desktop dismissal failed')

            # Exercise the same HUD preview as the indicator settings page.
            subprocess.run([env['KITT_BIN'], 'indicador'], env=env, check=True, timeout=5)
            ok, state = self.lab.wait(lambda s: any(w['firstShown'] for w in cards(s)))
            self.assertTrue(ok, str(state['windows']))
            hud = cards(state)[0]
            first = hud['firstShown']
            area = state['monitors'][monitor] if monitor else state['workArea']
            self.assertEqual(first['x'], area['x'] + (area['width'] - first['width']) // 2)
            self.assertEqual(first['y'], area['y'] + area['height'] - first['height'])
            self.assertTrue(hud['above'])
            pump(.4)
            final = cards(self.lab.state())[0]
            if os.environ.get('KITT_LAB_RESET') == '1':
                self.assertGreaterEqual(final['positionsAfterShown'], 2)
            else:
                self.assertEqual(final['positionsAfterShown'], 0)
            self.assertEqual(final['rect'], first)
            x, y = first['x'], first['y']
            outside = self.lab.call('Pick', 'dd', x + 2., y + 2.)
            inside = self.lab.call('Pick', 'dd', x + first['width'] / 2, y + first['height'] / 2)
            self.assertNotIn('SurfaceActorWayland', outside)
            self.assertIn('SurfaceActorWayland', inside)
            self.lab.call('SetProviderEnabled', 'b', False)
            self.assertTrue(self.lab.wait(lambda s: all(not w['above'] for w in cards(s)))[0])
            self.addCleanup(self.lab.call, 'SetProviderEnabled', 'b', True)
            self.assertTrue(self.lab.wait(lambda s: not s['indicators'])[0])
            pump(.6)
            self.lab.call('SetProviderEnabled', 'b', True)
            self.answer('Allow')
            self.indicator('Kitt Dictation')
            self.lab.click_rect(self.indicator('Kitt')['rect'], button=3)
            self.lab.click_rect(self.menu_item('Revoke access for this app')['rect'])
            self.assertTrue(self.lab.wait(lambda s: not s['indicators'])[0])
            pump(.5)
            self.assertIsNone(p.poll())
            self.lab.call('SetProviderEnabled', 'b', False)
            pump(.3)
            self.lab.call('SetProviderEnabled', 'b', True)
            pump(.8)
            self.assertFalse(self.lab.state()['dialogs'], 'revocation must stop reconnects')
        finally:
            p.terminate()
            p.wait(timeout=5)
