class Policy {
    static boolean accepted(int tier, boolean basic, boolean plus, boolean premium, boolean fallback) {
        switch (tier) {
            case 1: return basic;
            case 2: return plus;
            case 3: return premium;
            default: return fallback;
        }
    }
}
