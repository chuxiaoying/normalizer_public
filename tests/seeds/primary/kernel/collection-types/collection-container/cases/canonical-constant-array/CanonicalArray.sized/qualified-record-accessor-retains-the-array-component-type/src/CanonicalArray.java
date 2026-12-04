record Manifest(String[] codes) {
    public java.lang.String[] codes() { return codes; }
}
class CanonicalArray {
    static int sized(boolean includeArchive) {
        String[] codes = includeArchive ? new String[] { "live", "archive" } : new String[] { "live" };
        return new Manifest(codes).codes().length;
    }
}
