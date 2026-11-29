import normalizer.intrinsics.N;

class Greeting {
    static String label(int[] values, @N.Nullable String prefix) {
        return prefix + (values[-1] > 0 ? "有" : "无");
    }
}
