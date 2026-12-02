import { json } from './page.js';

let form = document.querySelector('form');

if (!window.PublicKeyCredential?.parseRequestOptionsFromJSON) {
  form.querySelector('fieldset').disabled = true;
  form.querySelector('p').hidden = false;
}

form.addEventListener('submit', async (event) => {
  event.preventDefault();

  let output = form.querySelector('output');
  output.textContent = '';

  let options = json();

  try {
    let credential = await navigator.credentials.get({
      publicKey: PublicKeyCredential.parseRequestOptionsFromJSON(options),
    });

    form.elements.credential.value = JSON.stringify(credential.toJSON());
  } catch (error) {
    if (error.name !== 'NotAllowedError') {
      output.textContent = error.message;
    }

    return;
  }

  form.submit();
});
