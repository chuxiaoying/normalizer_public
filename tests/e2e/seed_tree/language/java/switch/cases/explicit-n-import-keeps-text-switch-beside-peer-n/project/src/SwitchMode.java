import normalizer.intrinsics.N;
class SwitchMode {
    static int classify(@N.Nullable String code) {
        switch (N.trim(code)) {
            case "open": return 41;
            default: return 17;
        }
    }
}
