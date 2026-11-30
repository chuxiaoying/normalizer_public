import normalizer.intrinsics.N;

final class Greeting {
    static String label(boolean useName, @N.Nullable String name) {
        return useName ? name : "Guest";
    }
}
