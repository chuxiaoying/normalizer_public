import normalizer.intrinsics.N;

class Profile {
    int score;
    int adjustment;

    void setAdjustment(int input) {
        adjustment = input;
    }

    int getAdjustment() {
        return adjustment;
    }
}

class ProfileService {
    @N.External
    private final ProfileClient client;

    ProfileService(ProfileClient client) {
        this.client = client;
    }

    int score(int accountId) {
        Profile local = new Profile();
        local.setAdjustment(accountId);
        Profile acquired = client.fetch(accountId);
        return acquired.score - local.getAdjustment();
    }
}

class ProfileClient {
    native Profile fetch(int accountId) throws ProfileUnavailable;
}

class ProfileUnavailable extends RuntimeException {}

class Beans {
    static final ProfileService ENTRY = new ProfileService(new ProfileClient());
}
