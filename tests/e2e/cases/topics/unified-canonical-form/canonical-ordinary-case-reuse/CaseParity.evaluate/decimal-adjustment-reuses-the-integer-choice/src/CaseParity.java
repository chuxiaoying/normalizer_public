class CaseParity {
    static double evaluate(boolean enabled, int a, int b, int shift, double adjustment) {
        int selected = enabled ? a : b;
        return adjustment * ((selected + shift) * (selected - shift));
    }
}
