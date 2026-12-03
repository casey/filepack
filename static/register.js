import { json } from './page.js';

let form = document.querySelector('form');

if (!window.PublicKeyCredential?.parseCreationOptionsFromJSON) {
  form.querySelector('fieldset').disabled = true;
  form.querySelector('p').hidden = false;
}

form.addEventListener('submit', async (event) => {
  event.preventDefault();

  let output = form.querySelector('output');
  output.textContent = '';

  let options = json();
  options.user.name = form.elements.username.value;
  options.user.displayName = form.elements.username.value;

  let fieldset = form.querySelector('fieldset');
  fieldset.disabled = true;

  try {
    let credential = await navigator.credentials.create({
      publicKey: PublicKeyCredential.parseCreationOptionsFromJSON(options),
    });

    form.elements.credential.value = JSON.stringify(credential.toJSON());
  } catch (error) {
    if (error.name !== 'NotAllowedError') {
      output.textContent = error.message;
    }

    return;
  } finally {
    fieldset.disabled = false;
  }

  form.submit();
});
