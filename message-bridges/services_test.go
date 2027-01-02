package main

import (
	"slices"
	"testing"

	"maunium.net/go/mautrix/bridgev2"
)

func TestEachServiceOffersItsCookieSignIn(t *testing.T) {
	t.Parallel()
	for _, name := range []string{"google_messages", "instagram"} {
		s, err := newService(name)
		if err != nil {
			t.Fatalf("%s: %v", name, err)
		}
		if !slices.ContainsFunc(s.network.GetLoginFlows(), func(f bridgev2.LoginFlow) bool { return f.ID == s.cookieSignIn }) {
			t.Errorf("%s has no sign-in named %q", name, s.cookieSignIn)
		}
	}
}

func TestUnknownServiceIsRefused(t *testing.T) {
	t.Parallel()
	if _, err := newService("telegraph"); err == nil {
		t.Error("an unknown service was accepted")
	}
}
