import normalizer.intrinsics.N;

class Greeting {
    static final Greeting INSTANCE = new Greeting();
    @N.EntryState long lastNamedDisplay;

    String label(boolean showName, String displayName, String genericLabel) {
        @N.Nullable String selected = showName ? markNamedDisplay(displayName) : null;
        if (showName) return selected;
        return genericLabel;
    }

    private String markNamedDisplay(String displayName) {
        lastNamedDisplay = N.currentTimeMillis();
        return displayName;
    }
}
