import normalizer.intrinsics.N;

class Profile {
    int score;
    Profile(int score) { this.score = score; }

    int getScore() { return this.score; }
}

class ProfileService {
    @N.External
    private final ProfileClient client;

    ProfileService(ProfileClient client) {
        this.client = client;
    }

    int score(int accountId) {
        Profile baseline = new Profile(accountId + 3);
        Profile selected = client.fetch(accountId);
        return baseline.getScore() - selected.getScore();
    }
}

class ProfileClient {
    native Profile fetch(int accountId) throws ProfileUnavailable;
}

class ProfileUnavailable extends RuntimeException {}

class Beans {
    static final ProfileService ENTRY = new ProfileService(new ProfileClient());
}
