//! Reader folders, with the store's rules.

use super::*;

impl FakeBackend {
    // --- reader folders --- the same rules as the store (folders.rs).
    pub(super) fn folders(&self) -> Vec<Folder> {
        let mut v = self.lock().rd.folders.clone();
        v.sort_by_key(|f| f.position);
        v
    }

    pub(super) fn subscription_folders(&self) -> HashMap<SubId, String> {
        self.lock().rd.filed.clone()
    }

    pub(super) fn create_folder(&self, name: &str) -> Result<Folder> {
        let name = fake_folder_name(name)?;
        let mut st = self.lock();
        fake_folder_unique(&st.rd.folders, &name, None)?;
        st.folder_seq += 1;
        let f = Folder {
            id: format!("fld-{}", st.folder_seq),
            name,
            position: st.rd.folders.len() as u32,
        };
        st.rd.folders.push(f.clone());
        Ok(f)
    }

    pub(super) fn rename_folder(&self, id: &str, name: &str) -> Result<()> {
        let name = fake_folder_name(name)?;
        let mut st = self.lock();
        fake_folder_unique(&st.rd.folders, &name, Some(id))?;
        let f = st
            .rd
            .folders
            .iter_mut()
            .find(|f| f.id == id)
            .ok_or(CoreError::NotFound)?;
        f.name = name;
        Ok(())
    }

    pub(super) fn delete_folder(&self, id: &str) -> Result<()> {
        let mut st = self.lock();
        let before = st.rd.folders.len();
        st.rd.folders.retain(|f| f.id != id);
        if st.rd.folders.len() == before {
            return Err(CoreError::NotFound);
        }
        st.rd.filed.retain(|_, f| f != id);
        st.rd.folders.sort_by_key(|f| f.position);
        for (i, f) in st.rd.folders.iter_mut().enumerate() {
            f.position = i as u32;
        }
        Ok(())
    }

    pub(super) fn move_folder(&self, id: &str, index: usize) -> Result<()> {
        let mut st = self.lock();
        st.rd.folders.sort_by_key(|f| f.position);
        let from = st
            .rd
            .folders
            .iter()
            .position(|f| f.id == id)
            .ok_or(CoreError::NotFound)?;
        let f = st.rd.folders.remove(from);
        let at = index.min(st.rd.folders.len());
        st.rd.folders.insert(at, f);
        for (i, f) in st.rd.folders.iter_mut().enumerate() {
            f.position = i as u32;
        }
        Ok(())
    }

    pub(super) fn set_subscription_folder(
        &self,
        sub_id: &SubId,
        folder: Option<&str>,
    ) -> Result<()> {
        let mut st = self.lock();
        match folder {
            None => {
                st.rd.filed.remove(sub_id);
            }
            Some(fid) => {
                if !st.rd.folders.iter().any(|f| f.id == fid) {
                    return Err(CoreError::NotFound);
                }
                st.rd.filed.insert(sub_id.clone(), fid.to_string());
            }
        }
        Ok(())
    }
}

// --- reader folders --- the store's name rules (blyg-core `store/folders.rs`).
fn fake_folder_name(name: &str) -> Result<String> {
    let n = name.split_whitespace().collect::<Vec<_>>().join(" ");
    if n.is_empty() {
        return Err(CoreError::Rejected {
            status: 400,
            message: "A folder needs a name".into(),
            details: vec![],
        });
    }
    Ok(n)
}

fn fake_folder_unique(folders: &[Folder], name: &str, except: Option<&str>) -> Result<()> {
    let clash = folders
        .iter()
        .any(|f| Some(f.id.as_str()) != except && f.name.to_lowercase() == name.to_lowercase());
    if clash {
        return Err(CoreError::Rejected {
            status: 409,
            message: format!("There's already a folder called “{name}”"),
            details: vec![],
        });
    }
    Ok(())
}
