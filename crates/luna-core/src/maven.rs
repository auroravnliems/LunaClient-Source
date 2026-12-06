//! Chuyển toạ độ Maven (`group:artifact:version[:classifier][@ext]`) thành đường dẫn file.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Coord {
    pub group: String,
    pub artifact: String,
    pub version: String,
    pub classifier: Option<String>,
    pub ext: String,
}

impl Coord {
    pub fn parse(name: &str) -> Option<Self> {
        let (body, ext) = match name.split_once('@') {
            Some((b, e)) => (b, e.to_owned()),
            None => (name, "jar".to_owned()),
        };
        let mut parts = body.split(':');
        let group = parts.next()?.to_owned();
        let artifact = parts.next()?.to_owned();
        let version = parts.next()?.to_owned();
        let classifier = parts.next().map(str::to_owned);
        if group.is_empty() || artifact.is_empty() || version.is_empty() {
            return None;
        }
        Some(Self { group, artifact, version, classifier, ext })
    }

    /// Đường dẫn tương đối theo chuẩn Maven, luôn dùng `/`.
    pub fn path(&self) -> String {
        let file = match &self.classifier {
            Some(c) => format!("{}-{}-{}.{}", self.artifact, self.version, c, self.ext),
            None => format!("{}-{}.{}", self.artifact, self.version, self.ext),
        };
        format!("{}/{}/{}/{}", self.group.replace('.', "/"), self.artifact, self.version, file)
    }

    /// Khoá để gộp thư viện trùng giữa loader và vanilla (bỏ qua phiên bản).
    pub fn dedupe_key(&self) -> String {
        format!("{}:{}:{}", self.group, self.artifact, self.classifier.as_deref().unwrap_or(""))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_classifier_and_ext() {
        let c = Coord::parse("org.lwjgl:lwjgl:3.3.3:natives-windows").unwrap();
        assert_eq!(c.path(), "org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3-natives-windows.jar");
        let c = Coord::parse("de.oceanlabs.mcp:mcp_config:1.20.1@zip").unwrap();
        assert_eq!(c.path(), "de/oceanlabs/mcp/mcp_config/1.20.1/mcp_config-1.20.1.zip");
        assert!(Coord::parse("broken").is_none());
    }
}
