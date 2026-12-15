use super::*;

#[derive(FromVariant)]
#[darling(forward_attrs(deco, doc, n))]
pub(crate) struct Variant {
  attrs: Vec<Attribute>,
  fields: Fields<Field>,
  ident: Ident,
}

impl Variant {
  pub(crate) fn parse(&self) -> Result<ParsedVariant> {
    if let Some(attr) = self.attrs.iter().find(|attr| attr.path().is_ident("deco")) {
      return Err(Error::new_spanned(
        attr,
        "`#[deco(...)]` attributes cannot be used on enum variants",
      ));
    }

    let mut fields = self
      .fields
      .iter()
      .map(Field::parse)
      .collect::<Result<Vec<ParsedField>>>()?;

    fields.sort_by_key(|field| field.n);

    validate_numbers(1, fields.iter().map(|field| (field.ident, field.n)))?;

    let n = number(&self.ident, &self.attrs)?;

    let description = Description::new(&self.ident, &self.attrs, "variant", true, true)?;

    Ok(ParsedVariant {
      description,
      fields,
      ident: &self.ident,
      n,
    })
  }
}
