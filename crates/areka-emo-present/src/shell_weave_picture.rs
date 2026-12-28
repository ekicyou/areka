//! `element` の画像の欄の `シェル:名前`。相手の画像かサーフェスを決め、写した先の欄へ書き換える。

use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use areka_parsers::package::points_outside;
use areka_parsers::shell::{Element, ElementClip, ElementPath, LenderId, split_lent_picture};

use super::log::{SELF_REFERENCE, fault_reason};
use super::{Holder, NoEntry, Side, Traced, Tracer};

/// `シェル:名前` の指す先。借り口は `Traced.lenders` の添字。
pub(crate) enum PictureTo {
    /// 相手のフォルダのファイル名。
    Image(usize, String),
    /// 相手での番号。
    Surface(usize, u32),
    /// 描かない（断ったか、見つからない）。
    Nothing,
}

/// 断った欄（書いたシェルのフォルダの字, 書かれた字, 理由）。
pub(crate) type RefusedPicture = (String, String, &'static str);

const OUTSIDE: &str = "画像の名前が相手のフォルダの外を指す";
const NO_NUMBER: &str = "相手に、その番号のサーフェスも同じ名前の画像も無い";

/// 合成シェルの作者が切り抜いた、相手の画像。
pub(crate) struct LentClip {
    pub heading: Rc<str>,
    pub element: u32,
    pub picture: ElementPath,
    pub clip: ElementClip,
}

/// 別のシェルを指す欄を、書いた順に並べる。
pub(super) fn lent_fields(elements: &[Element]) -> Vec<String> {
    let fields = elements.iter().map(|e| e.path.as_str());
    let lent = fields.filter(|field| split_lent_picture(field).is_some());
    lent.map(str::to_string).collect()
}

impl Tracer<'_> {
    /// `writer` が書いた欄 `field` の指す先を決め、相手のサーフェスなら使うものに足す。
    pub(super) fn lend(&mut self, writer: &Side, field: &str) {
        let key = (writer.clone(), field.to_string());
        if self.traced.pictures.contains_key(&key) {
            return;
        }
        let to = self.aim_picture(writer, field).unwrap_or_else(|reason| {
            let refused = (writer.0.clone(), field.to_string(), reason);
            self.traced.refused_pictures.insert(refused);
            PictureTo::Nothing
        });
        self.traced.pictures.insert(key, to);
    }

    fn aim_picture(&mut self, writer: &Side, field: &str) -> Result<PictureTo, &'static str> {
        let Some((lender, picture)) = split_lent_picture(field) else {
            return Ok(PictureTo::Nothing);
        };
        let lender = lender.map_err(fault_reason)?;
        if points_outside(picture) {
            return Err(OUTSIDE);
        }
        let at = match self.entry(writer, &lender, 0) {
            Ok(at) => at,
            Err(NoEntry::Own) => return Err(SELF_REFERENCE),
            Err(NoEntry::Full) => return Ok(PictureTo::Nothing),
        };
        let Ok(borrowed) = &mut self.traced.lenders[at].found else {
            return Ok(PictureTo::Nothing);
        };
        if !picture.bytes().all(|b| b.is_ascii_digit()) {
            return Ok(PictureTo::Image(at, picture.to_string()));
        }
        let read = &self.traced.shells[borrowed.shell];
        let id = picture.parse().ok();
        if let Some(id) = id.filter(|id| read.uses.contains_key(id)) {
            self.take(&Holder::Lender(at), id);
            return Ok(PictureTo::Surface(at, id));
        }
        if let Some(file) = read.digit_images.get(picture) {
            return Ok(PictureTo::Image(at, file.clone()));
        }
        match id {
            Some(id) if writer.0 == self.traced.own => {
                borrowed.missing.insert(id);
                Ok(PictureTo::Nothing)
            }
            _ => Err(NO_NUMBER),
        }
    }
}

impl Traced {
    /// 借り口 `writer` のシェルが書いた欄 `field` を、写した先の欄へ直す。
    ///
    /// 指す先が無ければ書かれた字のまま残す（画像として読むと決まるが、焼く一覧には入らないので描かれない）。
    /// サーフェスを置く欄の借り口は、書いたシェルのものにする。
    pub(super) fn lent_path(
        &self,
        writer: LenderId,
        field: &str,
        numbers: &BTreeMap<(LenderId, u32), u32>,
    ) -> ElementPath {
        let side = match writer.0.checked_sub(1) {
            None => Some((self.own.clone(), 0)),
            Some(at) => {
                let lender = &self.lenders[at as usize];
                let found = lender.found.as_ref().ok();
                found.map(|borrowed| (borrowed.located.key.clone(), lender.side))
            }
        };
        let to = side.and_then(|side| self.pictures.get(&(side, field.to_string())));
        let path = match to {
            Some(PictureTo::Image(at, file)) => {
                Some(ElementPath::lent(file.clone(), LenderId(*at as u32 + 1)))
            }
            Some(PictureTo::Surface(at, id)) => numbers
                .get(&(LenderId(*at as u32 + 1), *id))
                .map(|number| ElementPath::lent(number.to_string(), writer)),
            Some(PictureTo::Nothing) | None => None,
        };
        path.unwrap_or_else(|| ElementPath::lent(field.to_string(), writer))
    }
}

/// 画像として読む欄（書いたシェルのフォルダの字, 書かれた字）。
pub(crate) fn image_fields(
    pictures: &BTreeMap<(Side, String), PictureTo>,
) -> BTreeSet<(&str, &str)> {
    let images = pictures
        .iter()
        .filter(|(_, to)| matches!(to, PictureTo::Image(..)));
    images
        .map(|((side, field), _)| (side.0.as_str(), field.as_str()))
        .collect()
}

/// 自前のブレス 1 つの `シェル:名前` の欄を書き換え、相手の画像を切り抜く行を `clips` へ足す。
pub(super) fn rewrite_own(
    elements: &mut [Element],
    traced: &Traced,
    numbers: &BTreeMap<(LenderId, u32), u32>,
    heading: impl Fn() -> Rc<str>,
    clips: &mut Vec<LentClip>,
) {
    for element in elements {
        if split_lent_picture(element.path.as_str()).is_none() {
            continue;
        }
        element.path = traced.lent_path(LenderId::default(), element.path.as_str(), numbers);
        if element.path.lender() != LenderId::default()
            && let Some(clip) = element.options.clipping()
        {
            clips.push(LentClip {
                heading: heading(),
                element: element.layer,
                picture: element.path.clone(),
                clip,
            });
        }
    }
}
