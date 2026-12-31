//! A `.picasa.ini` fájlok olvasása és írása.
//!
//! A `.picasa.ini`-t kizárólag ez a csomag írja. Módosítás nélküli beolvasás és visszaírás bájtra
//! egyezik; az ismeretlen kulcsok érintetlenül megmaradnak.
#![forbid(unsafe_code)]

mod album_torles;
pub mod backuphash;
mod casefold_table;
pub mod db3_arc;
pub mod db3_atvetel;
mod db3_formatum;
pub mod db3_futtato;
pub mod folder_category;
pub mod iras;
pub mod mezok;
pub mod tulajdonsag;

use casefold_table::CASEFOLD_DIFFERENCES;
use std::fmt;
use std::ops::Range;

/// A PicasaPy fájlbetöltője által választott kódolás.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Encoding {
    Utf8,
    Latin1,
}

impl Encoding {
    /// A PicasaPy-val egyező kódolásnév.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Utf8 => "utf-8",
            Self::Latin1 => "latin-1",
        }
    }
}

/// Egy sor lezárása. A magányos CR a PicasaPy szerint a sor szövegének része.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LineEnding {
    None,
    Lf,
    CrLf,
}

impl LineEnding {
    /// A sorvég pontos bájtjai.
    pub const fn as_bytes(self) -> &'static [u8] {
        match self {
            Self::None => b"",
            Self::Lf => b"\n",
            Self::CrLf => b"\r\n",
        }
    }
}

/// A beolvasáskor vagy szerializáláskor fellépő hiba.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum IniError {
    AllocationFailed,
    LengthOverflow,
    SectionCollision,
    /// A meglévő szűrőlánc hibás tagja miatt a mappa nem íródott.
    HibasLanc,
}

impl fmt::Display for IniError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AllocationFailed => formatter.write_str("nem foglalható le az INI tárhelye"),
            Self::LengthOverflow => formatter.write_str("az INI mérete túl nagy"),
            Self::SectionCollision => formatter.write_str("a cél szakasz már létezik"),
            Self::HibasLanc => formatter.write_str("a meglévő szűrőlánc hibás tagot tartalmaz"),
        }
    }
}

impl std::error::Error for IniError {}

#[derive(Clone, Debug)]
struct LineRecord {
    text: Range<usize>,
    ending: LineEnding,
    equals: Option<usize>,
}

#[derive(Clone, Debug)]
struct SectionRecord {
    name: Range<usize>,
    header: usize,
    lines: Range<usize>,
}

/// Egy PicasaPy szabályai szerint beolvasott `.picasa.ini` dokumentum.
///
/// A szerializáló a sorokból, szakaszokból, sorvégekből, BOM-ból és kódolásból
/// építi fel a kimenetet. A szöveges nézet érvényes UTF-8 vagy latin-1 dekódolás.
#[derive(Clone, Debug)]
pub struct IniDocument {
    text: String,
    encoding: Encoding,
    bom: bool,
    lines: Vec<LineRecord>,
    preamble: Range<usize>,
    sections: Vec<SectionRecord>,
}

impl IniDocument {
    /// Bájtsor beolvasása. A fájl-I/O a hívó feladata.
    pub fn parse(input: &[u8]) -> Result<Self, IniError> {
        let bom = input.starts_with(b"\xef\xbb\xbf");
        let body_start = if bom { 3 } else { 0 };
        let body = &input[body_start..];
        let (text, encoding) = decode_body(body)?;

        let mut document = Self {
            text,
            encoding,
            bom,
            lines: Vec::new(),
            preamble: 0..0,
            sections: Vec::new(),
        };
        document.parse_lines()?;
        Ok(document)
    }

    /// A PicasaPy által kiválasztott karakterkódolás.
    pub const fn encoding(&self) -> Encoding {
        self.encoding
    }

    /// Igaz, ha a bemenet UTF-8 BOM-mal kezdődött.
    pub const fn has_bom(&self) -> bool {
        self.bom
    }

    /// A szakasz előtti sorok, eredeti sorrendben.
    pub fn preamble(&self) -> impl Iterator<Item = IniLine<'_>> {
        let document = self;
        self.preamble
            .clone()
            .map(move |index| IniLine { document, index })
    }

    /// Minden szakasz az eredeti sorrendben, az ismétlődőkkel együtt.
    pub fn sections(&self) -> impl ExactSizeIterator<Item = IniSection<'_>> {
        self.sections
            .iter()
            .enumerate()
            .map(|(index, _)| IniSection {
                document: self,
                index,
            })
    }

    /// Szakasz keresése: pontos név először, majd kis-nagybetűtűrő visszaesés.
    pub fn section(&self, name: &str) -> Option<IniSection<'_>> {
        let mut folded_match = None;
        for (index, section) in self.sections.iter().enumerate() {
            let section_name = &self.text[section.name.clone()];
            if section_name == name {
                return Some(IniSection {
                    document: self,
                    index,
                });
            }
            if folded_match.is_none() && python_casefold_eq(section_name, name) {
                folded_match = Some(index);
            }
        }
        folded_match.map(|index| IniSection {
            document: self,
            index,
        })
    }

    /// A tárolt szerkezetből előállított bájtsor.
    pub fn serialize(&self) -> Result<Vec<u8>, IniError> {
        let body_len = self.line_indices().try_fold(0usize, |total, index| {
            let record = &self.lines[index];
            let line_text = &self.text[record.text.clone()];
            let text_len = match self.encoding {
                Encoding::Utf8 => line_text.len(),
                Encoding::Latin1 => line_text.chars().count(),
            };
            total
                .checked_add(text_len)
                .and_then(|length| length.checked_add(record.ending.as_bytes().len()))
                .ok_or(IniError::LengthOverflow)
        })?;
        let bom_len = if self.bom { 3 } else { 0 };
        let output_len = body_len
            .checked_add(bom_len)
            .ok_or(IniError::LengthOverflow)?;
        let mut output = Vec::new();
        output
            .try_reserve_exact(output_len)
            .map_err(|_| IniError::AllocationFailed)?;
        if self.bom {
            output.extend_from_slice(b"\xef\xbb\xbf");
        }
        for index in self.line_indices() {
            let record = &self.lines[index];
            let line_text = &self.text[record.text.clone()];
            match self.encoding {
                Encoding::Utf8 => output.extend_from_slice(line_text.as_bytes()),
                Encoding::Latin1 => {
                    output.extend(line_text.chars().map(|character| character as u8));
                }
            }
            output.extend_from_slice(record.ending.as_bytes());
        }
        Ok(output)
    }

    fn line_indices(&self) -> impl Iterator<Item = usize> + '_ {
        self.preamble.clone().chain(
            self.sections
                .iter()
                .flat_map(|section| std::iter::once(section.header).chain(section.lines.clone())),
        )
    }

    fn parse_lines(&mut self) -> Result<(), IniError> {
        let text_len = self.text.len();
        let mut start = 0;
        let mut preamble_end = 0;
        let mut current_section = None;

        for index in 0..text_len {
            if self.text.as_bytes()[index] == b'\n' {
                let (content_end, ending) =
                    if index > start && self.text.as_bytes()[index - 1] == b'\r' {
                        (index - 1, LineEnding::CrLf)
                    } else {
                        (index, LineEnding::Lf)
                    };
                self.push_line(
                    start..content_end,
                    ending,
                    &mut preamble_end,
                    &mut current_section,
                )?;
                start = index + 1;
            }
        }
        if start < text_len {
            self.push_line(
                start..text_len,
                LineEnding::None,
                &mut preamble_end,
                &mut current_section,
            )?;
        }
        self.preamble = 0..preamble_end;
        Ok(())
    }

    fn push_line(
        &mut self,
        text_range: Range<usize>,
        ending: LineEnding,
        preamble_end: &mut usize,
        current_section: &mut Option<usize>,
    ) -> Result<(), IniError> {
        let line_text = &self.text[text_range.clone()];
        let equals = if line_text.starts_with('#') || line_text.starts_with(';') {
            None
        } else {
            line_text.find('=').map(|offset| text_range.start + offset)
        };
        let name = section_name_range(line_text)
            .map(|name| (text_range.start + name.start)..(text_range.start + name.end));

        self.lines
            .try_reserve(1)
            .map_err(|_| IniError::AllocationFailed)?;
        let line_index = self.lines.len();
        self.lines.push(LineRecord {
            text: text_range,
            ending,
            equals,
        });

        if let Some(name) = name {
            if let Some(previous) = *current_section {
                self.sections[previous].lines.end = line_index;
            }
            self.sections
                .try_reserve(1)
                .map_err(|_| IniError::AllocationFailed)?;
            self.sections.push(SectionRecord {
                name,
                header: line_index,
                lines: line_index + 1..line_index + 1,
            });
            *current_section = Some(self.sections.len() - 1);
        } else if let Some(current) = *current_section {
            self.sections[current].lines.end = line_index + 1;
        } else {
            *preamble_end = line_index + 1;
        }
        Ok(())
    }
}

/// Egy sor olvasható, a dokumentumhoz kötött nézete.
#[derive(Clone, Copy, Debug)]
pub struct IniLine<'a> {
    document: &'a IniDocument,
    index: usize,
}

impl<'a> IniLine<'a> {
    /// A sor szövege sorvég nélkül.
    pub fn text(self) -> &'a str {
        let range = &self.document.lines[self.index].text;
        &self.document.text[range.clone()]
    }

    /// A sor eredeti sorvége.
    pub fn ending(self) -> LineEnding {
        self.document.lines[self.index].ending
    }

    /// Kulcs-érték sor esetén az első `=` előtti és utáni szöveg.
    pub fn key_value(self) -> Option<(&'a str, &'a str)> {
        let record = &self.document.lines[self.index];
        let equals = record.equals?;
        let key = &self.document.text[record.text.start..equals];
        let value = &self.document.text[equals + 1..record.text.end];
        Some((key, value))
    }
}

/// Egy szakasz olvasható nézete.
#[derive(Clone, Copy, Debug)]
pub struct IniSection<'a> {
    document: &'a IniDocument,
    index: usize,
}

impl<'a> IniSection<'a> {
    /// A szakaszfejléc belső neve.
    pub fn name(self) -> &'a str {
        let range = &self.document.sections[self.index].name;
        &self.document.text[range.clone()]
    }

    /// A szakasz eredeti fejlécsora.
    pub fn header(self) -> IniLine<'a> {
        IniLine {
            document: self.document,
            index: self.document.sections[self.index].header,
        }
    }

    /// A fejléc utáni sorok, beleértve a megjegyzéseket és az üreseket.
    pub fn lines(self) -> impl Iterator<Item = IniLine<'a>> + 'a {
        let document = self.document;
        self.document.sections[self.index]
            .lines
            .clone()
            .map(move |index| IniLine { document, index })
    }

    /// A szakasz kulcs-érték sorai eredeti sorrendben.
    pub fn items(self) -> impl Iterator<Item = (&'a str, &'a str)> + 'a {
        self.lines().filter_map(IniLine::key_value)
    }

    /// Az első, kis-nagybetűtől független kulcstalálat értéke.
    pub fn get(self, key: &str) -> Option<&'a str> {
        self.items()
            .find(|(candidate, _)| python_casefold_eq(candidate, key))
            .map(|(_, value)| value)
    }
}

fn decode_body(body: &[u8]) -> Result<(String, Encoding), IniError> {
    if let Ok(valid) = std::str::from_utf8(body) {
        let mut text = String::new();
        text.try_reserve_exact(valid.len())
            .map_err(|_| IniError::AllocationFailed)?;
        text.push_str(valid);
        return Ok((text, Encoding::Utf8));
    }

    let capacity = body.len().checked_mul(2).ok_or(IniError::LengthOverflow)?;
    let mut text = String::new();
    text.try_reserve_exact(capacity)
        .map_err(|_| IniError::AllocationFailed)?;
    for byte in body {
        text.push(char::from(*byte));
    }
    Ok((text, Encoding::Latin1))
}

fn section_name_range(line: &str) -> Option<Range<usize>> {
    let trimmed = line.trim_matches(is_python_whitespace);
    if !trimmed.starts_with('[') || !trimmed.ends_with(']') || trimmed.chars().count() <= 2 {
        return None;
    }
    let leading = line.len() - line.trim_start_matches(is_python_whitespace).len();
    let start = leading + 1;
    let end = leading + trimmed.len() - 1;
    Some(start..end)
}

fn is_python_whitespace(character: char) -> bool {
    character.is_whitespace() || matches!(character, '\u{001c}'..='\u{001f}')
}

fn python_casefold_eq(left: &str, right: &str) -> bool {
    CaseFold::new(left).eq(CaseFold::new(right))
}

struct CaseFold<'a> {
    source: std::str::Chars<'a>,
    pending: [char; 3],
    pending_len: usize,
    pending_index: usize,
}

impl<'a> CaseFold<'a> {
    fn new(source: &'a str) -> Self {
        Self {
            source: source.chars(),
            pending: ['\0'; 3],
            pending_len: 0,
            pending_index: 0,
        }
    }

    fn add_lowercase(&mut self, character: char) {
        for lowered in character.to_lowercase() {
            if self.pending_len < self.pending.len() {
                self.pending[self.pending_len] = lowered;
                self.pending_len += 1;
            }
        }
    }
}

impl Iterator for CaseFold<'_> {
    type Item = char;

    fn next(&mut self) -> Option<Self::Item> {
        if self.pending_index < self.pending_len {
            let next = self.pending[self.pending_index];
            self.pending_index += 1;
            return Some(next);
        }

        let character = self.source.next()?;
        self.pending = ['\0'; 3];
        self.pending_len = 0;
        self.pending_index = 0;
        if let Ok(index) =
            CASEFOLD_DIFFERENCES.binary_search_by_key(&character, |(candidate, _, _)| *candidate)
        {
            for folded in CASEFOLD_DIFFERENCES[index].2.chars() {
                if self.pending_len < self.pending.len() {
                    self.pending[self.pending_len] = folded;
                    self.pending_len += 1;
                }
            }
        } else {
            self.add_lowercase(character);
        }
        self.next()
    }
}

#[cfg(test)]
#[path = "folder_category_904_tesztek.rs"]
mod folder_category_904_tesztek;
#[cfg(test)]
#[path = "iras_tesztek.rs"]
mod iras_tesztek;
#[cfg(test)]
#[path = "szakasz_tesztek.rs"]
mod szakasz_tesztek;
#[cfg(test)]
mod tests;
