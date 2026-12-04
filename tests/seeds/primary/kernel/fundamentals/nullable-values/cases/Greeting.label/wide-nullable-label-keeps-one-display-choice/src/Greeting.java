import normalizer.intrinsics.N;

class Greeting {
    static String label(boolean show, String token) {
        String label = token + token;
        label = label + label;
        label = label + label;
        label = label + label;
        label = label + label;
        label = label + label;
        label = label + label;
        label = label + label;
        label = label + label;
        label = label + label;
        label = label + label;
        @N.Nullable String selected = show ? label : null;
        return selected + "]";
    }
}
