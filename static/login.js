let form = document.querySelector('form');

if (!window.PublicKeyCredential?.parseRequestOptionsFromJSON) {
  form.querySelector('fieldset').disabled = true;
  form.querySelector('p').hidden = false;
}

form.addEventListener('submit', async (event) => {
  event.preventDefault();

  let output = form.querySelector('output');
  output.textContent = '';

  let fieldset = form.querySelector('fieldset');
  fieldset.disabled = true;

  try {
    let response = await fetch('/challenge', { method: 'POST' });

    if (!response.ok) {
      throw new Error(await response.text());
    }

    let credential = await navigator.credentials.get({
      publicKey: PublicKeyCredential.parseRequestOptionsFromJSON(await response.json()),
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
