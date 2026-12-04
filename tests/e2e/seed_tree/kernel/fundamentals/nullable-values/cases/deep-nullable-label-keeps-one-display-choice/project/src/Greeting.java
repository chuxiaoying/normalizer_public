import normalizer.intrinsics.N;

class Greeting {
    static String label(boolean takeName, String first, String second) {
        String s = first;
        s = s + first + second + first + second + first + second;
        s = s + first + second + first + second + first + second;
        s = s + first + second + first + second + first + second;
        s = s + first + second + first + second + first + second;
        s = s + first + second + first + second + first + second;
        s = s + first + second + first + second + first + second;
        s = s + first + second + first + second + first + second;
        s = s + first + second + first + second + first + second;
        s = s + first + second + first + second + first + second;
        @N.Nullable String choice = takeName ? s : null;
        return "[" + choice + "]";
    }
}
