const { app, BrowserWindow, Menu, shell, session } = require('electron');
const { sites, navigationPolicy } = require('./navigation.cjs');

let window;

function openExternal(url) {
  if (navigationPolicy(url) === 'external') void shell.openExternal(url);
}

function createWindow() {
  window = new BrowserWindow({
    width: 1280,
    height: 850,
    webPreferences: {
      sandbox: true,
      contextIsolation: true,
      nodeIntegration: false,
    },
  });
  window.webContents.setWindowOpenHandler(({ url }) => {
    if (navigationPolicy(url) === 'internal') void window.loadURL(url);
    else openExternal(url);
    return { action: 'deny' };
  });
  window.webContents.on('will-navigate', (event, url) => {
    if (navigationPolicy(url) !== 'internal') {
      event.preventDefault();
      openExternal(url);
    }
  });
  window.webContents.on('will-redirect', (event, url) => {
    if (navigationPolicy(url) !== 'internal') {
      event.preventDefault();
      openExternal(url);
    }
  });
  void window.loadURL(sites.site);
}

app.whenReady().then(() => {
  session.defaultSession.setPermissionRequestHandler(
    (_contents, _permission, callback) => callback(false),
  );
  Menu.setApplicationMenu(
    Menu.buildFromTemplate([
      {
        label: 'Baú de Berries',
        submenu: [
          ...Object.entries(sites).map(([key, url]) => ({
            label: { site: 'Site', social: 'Social', loja: 'Loja' }[key],
            click: () => (window ? void window.loadURL(url) : createWindow()),
          })),
          { type: 'separator' },
          { role: 'quit', label: 'Sair' },
        ],
      },
      {
        label: 'Editar',
        submenu: [
          { role: 'undo' },
          { role: 'redo' },
          { type: 'separator' },
          { role: 'cut' },
          { role: 'copy' },
          { role: 'paste' },
        ],
      },
      {
        label: 'Exibir',
        submenu: [{ role: 'reload' }, { role: 'togglefullscreen' }],
      },
    ]),
  );
  createWindow();
  app.on('activate', () => {
    if (!BrowserWindow.getAllWindows().length) createWindow();
  });
});
app.on('window-all-closed', () => {
  if (process.platform !== 'darwin') app.quit();
});
