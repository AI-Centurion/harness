package main

import (
	"fmt"

	"go.mau.fi/mautrix-gmessages/pkg/connector"
	"gopkg.in/yaml.v3"
	"maunium.net/go/mautrix/bridgev2"
)

// newService is the bridge's side that talks to the messaging service, with its default settings.
func newService(name string) (bridgev2.NetworkConnector, error) {
	switch name {
	case "google_messages":
		google := &connector.GMConnector{}
		if err := yaml.Unmarshal([]byte(connector.ExampleConfig), &google.Config); err != nil {
			return nil, err
		}
		// The name the phone shows under Device pairing.
		google.Config.DeviceMeta.OS = "Harness"
		return google, nil
	}
	return nil, fmt.Errorf("unknown service %q", name)
}
