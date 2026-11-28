using AutoSettingsPage.Models;

namespace Pixeval.Models.Settings;

public interface IEntryControl<in TEntry> where TEntry : ISettingsEntry
{
    TEntry Entry { set; }
}
