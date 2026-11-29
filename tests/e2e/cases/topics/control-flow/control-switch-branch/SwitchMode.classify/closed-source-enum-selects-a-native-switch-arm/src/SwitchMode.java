enum DispatchMode {
    EXPRESS, STANDARD
}

class SwitchMode {
    static int classify(boolean urgent) {
        DispatchMode mode = urgent ? DispatchMode.EXPRESS : DispatchMode.STANDARD;
        return switch (mode) {
            case EXPRESS -> 41;
            case STANDARD -> 17;
        };
    }
}
